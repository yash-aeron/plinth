use crate::playlists::{
    compile_smart_where, default_smart_playlists, PlaylistDetail, SavedEqPreset, SmartPlaylistSpec,
};
use crate::scanner::{scan_folders, ScannedTrack};
use crate::{AlbumSummary, ArtistSummary, FolderSummary, LibraryError, ScanResult, TrackMeta};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct LibraryDb {
    pub(crate) conn: Connection,
}

impl LibraryDb {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, LibraryError> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, LibraryError> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init()?;
        Ok(db)
    }

    fn init(&self) -> Result<(), LibraryError> {
        self.conn.execute_batch(include_str!("schema.sql"))?;
        Ok(())
    }

    pub fn add_folder(&self, path: &str) -> Result<(), LibraryError> {
        let now = unix_now();
        self.conn.execute(
            "INSERT OR IGNORE INTO watched_folders(path, added_at) VALUES (?1, ?2)",
            params![path, now],
        )?;
        Ok(())
    }

    pub fn remove_folder(&self, path: &str) -> Result<(), LibraryError> {
        self.conn
            .execute("DELETE FROM watched_folders WHERE path = ?1", params![path])?;
        let trimmed = path.trim_end_matches(['/', '\\']);
        let sep_pattern = if path.contains('\\') || trimmed.contains('\\') {
            format!("{}\\\\%", escape_like(trimmed))
        } else {
            format!("{}/%", escape_like(trimmed))
        };
        let alt_pattern = format!("{}/%", escape_like(trimmed));
        self.conn.execute(
            "DELETE FROM tracks WHERE folder = ?1 OR path LIKE ?2 ESCAPE '\\' OR path LIKE ?3 ESCAPE '\\'",
            params![path, sep_pattern, alt_pattern],
        )?;
        Ok(())
    }

    pub fn list_folders(&self) -> Result<Vec<String>, LibraryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT path FROM watched_folders ORDER BY added_at ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn scan_all_folders<F>(&mut self, on_progress: F) -> Result<ScanResult, LibraryError>
    where
        F: Fn(usize, usize) + Sync + Send,
    {
        let folders = self.list_folders()?;
        let scanned = scan_folders(&folders, on_progress);
        self.upsert_scanned_batch(&scanned, &folders)
    }

    pub fn upsert_scanned_batch(
        &mut self,
        tracks: &[ScannedTrack],
        active_folders: &[String],
    ) -> Result<ScanResult, LibraryError> {
        let tx = self.conn.transaction()?;
        let mut covers_cached = 0usize;
        let mut seen_paths = HashSet::with_capacity(tracks.len());

        for item in tracks {
            seen_paths.insert(item.meta.path.as_str());
            covers_cached += upsert_scanned_row(&tx, item)?;
        }

        // Remove stale tracks that are no longer present in watched folders.
        let existing_paths: Vec<String> = {
            let mut stmt = tx.prepare("SELECT path FROM tracks")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let mut removed_tracks = 0usize;
        for existing in existing_paths {
            let existing_path = Path::new(&existing);
            let under_active = active_folders
                .iter()
                .any(|f| existing_path.starts_with(Path::new(f)));
            if !under_active || !seen_paths.contains(existing.as_str()) {
                removed_tracks += tx.execute("DELETE FROM tracks WHERE path = ?1", params![existing])?;
            }
        }

        tx.commit()?;
        Ok(ScanResult {
            scanned_files: tracks.len(),
            indexed_tracks: tracks.len(),
            removed_tracks,
            covers_cached,
        })
    }

    /// Upserts one or more scanned/imported tracks without pruning unrelated library rows.
    pub fn upsert_scanned_entries(
        &mut self,
        tracks: &[ScannedTrack],
    ) -> Result<Vec<TrackMeta>, LibraryError> {
        let tx = self.conn.transaction()?;
        for item in tracks {
            let _ = upsert_scanned_row(&tx, item)?;
        }
        tx.commit()?;
        Ok(tracks.iter().map(|t| t.meta.clone()).collect())
    }

    pub fn list_tracks(&self) -> Result<Vec<TrackMeta>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, folder, title, artist, album, album_artist,
                    track_number, disc_number, year, genre, composer,
                    duration_ms, codec, sample_rate_hz, bit_depth, bitrate_kbps,
                    lossless, bpm, replay_gain_track_db, replay_gain_album_db,
                    cover_hash, sleeve_tint, added_at
             FROM tracks
             ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, COALESCE(disc_number, 1), COALESCE(track_number, 0), title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_track(&self, id: &str) -> Result<Option<TrackMeta>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, folder, title, artist, album, album_artist,
                    track_number, disc_number, year, genre, composer,
                    duration_ms, codec, sample_rate_hz, bit_depth, bitrate_kbps,
                    lossless, bpm, replay_gain_track_db, replay_gain_album_db,
                    cover_hash, sleeve_tint, added_at
             FROM tracks WHERE id = ?1",
        )?;
        Ok(stmt.query_row(params![id], row_to_track).optional()?)
    }

    pub fn search_tracks(&self, query: &str) -> Result<Vec<TrackMeta>, LibraryError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.list_tracks();
        }

        let tokens: Vec<String> = trimmed
            .split_whitespace()
            .map(|tok| tok.replace('"', ""))
            .filter(|tok| !tok.is_empty())
            .map(|tok| format!("\"{tok}\"*"))
            .collect();

        if !tokens.is_empty() {
            let fts_expr = tokens.join(" ");
            let sql = "SELECT t.id, t.path, t.folder, t.title, t.artist, t.album, t.album_artist,
                              t.track_number, t.disc_number, t.year, t.genre, t.composer,
                              t.duration_ms, t.codec, t.sample_rate_hz, t.bit_depth, t.bitrate_kbps,
                              t.lossless, t.bpm, t.replay_gain_track_db, t.replay_gain_album_db,
                              t.cover_hash, t.sleeve_tint, t.added_at
                       FROM tracks_fts f
                       JOIN tracks t ON t.rowid = f.rowid
                       WHERE tracks_fts MATCH ?1
                       ORDER BY rank";
            if let Ok(mut stmt) = self.conn.prepare(sql) {
                if let Ok(rows) = stmt.query_map(params![fts_expr], row_to_track) {
                    let collected: Result<Vec<_>, _> = rows.collect();
                    if let Ok(list) = collected {
                        if !list.is_empty() {
                            return Ok(list);
                        }
                    }
                }
            }
        }

        // Safe substring fallback for punctuation or mid-word queries.
        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let like = format!("%{escaped}%");
        let mut stmt = self.conn.prepare(
            "SELECT id, path, folder, title, artist, album, album_artist,
                    track_number, disc_number, year, genre, composer,
                    duration_ms, codec, sample_rate_hz, bit_depth, bitrate_kbps,
                    lossless, bpm, replay_gain_track_db, replay_gain_album_db,
                    cover_hash, sleeve_tint, added_at
             FROM tracks
             WHERE title LIKE ?1 ESCAPE '\\' OR artist LIKE ?1 ESCAPE '\\' OR album LIKE ?1 ESCAPE '\\'
                OR COALESCE(genre, '') LIKE ?1 ESCAPE '\\' OR codec LIKE ?1 ESCAPE '\\' OR path LIKE ?1 ESCAPE '\\'
             ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, COALESCE(track_number, 0)",
        )?;
        let rows = stmt.query_map(params![like], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_albums(&self) -> Result<Vec<AlbumSummary>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT album,
                    COALESCE(MAX(album_artist), MAX(artist)) AS album_artist,
                    MAX(year) AS year,
                    COUNT(*) AS track_count,
                    SUM(duration_ms) AS total_duration_ms,
                    MAX(cover_hash) AS cover_hash,
                    MAX(sleeve_tint) AS sleeve_tint
             FROM tracks
             GROUP BY album, COALESCE(album_artist, artist)
             ORDER BY album COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |row| {
            let title: String = row.get(0)?;
            let artist: String = row.get(1)?;
            let id = format!("{artist}::{title}");
            Ok(AlbumSummary {
                id,
                title,
                artist,
                year: row.get::<_, Option<i64>>(2)?.map(|y| y as u16),
                track_count: row.get::<_, i64>(3)? as u32,
                total_duration_ms: row.get::<_, i64>(4)? as u64,
                cover_hash: row.get(5)?,
                sleeve_tint: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_artists(&self) -> Result<Vec<ArtistSummary>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT artist,
                    COUNT(*) AS track_count,
                    COUNT(DISTINCT album) AS album_count,
                    SUM(duration_ms) AS total_duration_ms
             FROM tracks
             GROUP BY artist
             ORDER BY artist COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ArtistSummary {
                name: row.get(0)?,
                track_count: row.get::<_, i64>(1)? as u32,
                album_count: row.get::<_, i64>(2)? as u32,
                total_duration_ms: row.get::<_, i64>(3)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_folder_summaries(&self) -> Result<Vec<FolderSummary>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT folder, COUNT(*) AS track_count, SUM(duration_ms) AS total_duration_ms
             FROM tracks
             GROUP BY folder
             ORDER BY folder COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(FolderSummary {
                folder: row.get(0)?,
                track_count: row.get::<_, i64>(1)? as u32,
                total_duration_ms: row.get::<_, i64>(2)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_cover_bytes(&self, hash: &str) -> Result<Option<(String, Vec<u8>)>, LibraryError> {
        self.conn
            .query_row(
                "SELECT mime, data FROM covers WHERE hash = ?1",
                params![hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn get_cover_data_url(&self, hash: &str) -> Result<Option<String>, LibraryError> {
        Ok(self
            .get_cover_bytes(hash)?
            .map(|(mime, bytes)| format!("data:{mime};base64,{}", BASE64.encode(bytes))))
    }

    pub fn get_waveform(&self, track_id: &str) -> Result<Option<Vec<f32>>, LibraryError> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT peaks_json FROM waveforms WHERE track_id = ?1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()?;

        match json {
            Some(s) => Ok(Some(serde_json::from_str(&s)?)),
            None => Ok(None),
        }
    }

    pub fn save_waveform(&self, track_id: &str, peaks: &[f32]) -> Result<(), LibraryError> {
        let json = serde_json::to_string(peaks)?;
        self.conn.execute(
            "INSERT INTO waveforms(track_id, peaks_json, computed_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET peaks_json = excluded.peaks_json, computed_at = excluded.computed_at",
            params![track_id, json, unix_now()],
        )?;
        Ok(())
    }

    pub fn list_tracks_in_folder(&self, folder: &str) -> Result<Vec<TrackMeta>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, folder, title, artist, album, album_artist,
                    track_number, disc_number, year, genre, composer,
                    duration_ms, codec, sample_rate_hz, bit_depth, bitrate_kbps,
                    lossless, bpm, replay_gain_track_db, replay_gain_album_db,
                    cover_hash, sleeve_tint, added_at
             FROM tracks
             WHERE folder = ?1
             ORDER BY COALESCE(disc_number, 1), COALESCE(track_number, 0), title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map(params![folder], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn upsert_single_scanned_track(
        &mut self,
        item: &ScannedTrack,
    ) -> Result<TrackMeta, LibraryError> {
        let mut list = self.upsert_scanned_entries(std::slice::from_ref(item))?;
        Ok(list.pop().unwrap_or_else(|| item.meta.clone()))
    }

    pub fn ensure_default_smart_playlists(&self) -> Result<(), LibraryError> {
        let count: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))?;
        if count == 0 {
            let now = unix_now();
            for (id, name, spec) in default_smart_playlists() {
                let rules_json = serde_json::to_string(&spec)?;
                self.conn.execute(
                    "INSERT OR IGNORE INTO playlists(id, name, is_smart, rules_json, updated_at)
                     VALUES (?1, ?2, 1, ?3, ?4)",
                    params![id, name, rules_json, now],
                )?;
            }
        }
        Ok(())
    }

    pub fn list_playlists(&self) -> Result<Vec<PlaylistDetail>, LibraryError> {
        self.ensure_default_smart_playlists()?;
        let mut stmt = self.conn.prepare(
            "SELECT id, name, is_smart, rules_json, updated_at
             FROM playlists
             ORDER BY is_smart DESC, updated_at DESC",
        )?;
        let rows: Vec<(String, String, i64, Option<String>, i64)> = stmt
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(rows.len());
        for (id, name, is_smart_i, rules_json, updated_at_unix) in rows {
            let is_smart = is_smart_i != 0;
            let rules: Option<SmartPlaylistSpec> = match rules_json {
                Some(ref s) => serde_json::from_str(s).ok(),
                None => None,
            };
            let track_count = if is_smart {
                self.eval_smart_tracks(rules.as_ref())?.len() as u32
            } else {
                self.conn.query_row(
                    "SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id = ?1",
                    params![id],
                    |r| r.get::<_, i64>(0),
                )? as u32
            };
            out.push(PlaylistDetail {
                id,
                name,
                is_smart,
                rules,
                track_count,
                updated_at_unix,
            });
        }
        Ok(out)
    }

    pub fn create_static_playlist(
        &mut self,
        name: &str,
        track_ids: &[String],
    ) -> Result<PlaylistDetail, LibraryError> {
        let now = unix_now();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let clean = name.trim();
        let id = format!(
            "pl-{}",
            blake3::hash(format!("{clean}-{nanos}").as_bytes()).to_hex()[..16].to_string()
        );
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO playlists(id, name, is_smart, rules_json, updated_at)
             VALUES (?1, ?2, 0, NULL, ?3)",
            params![id, clean, now],
        )?;
        let mut inserted = 0u32;
        for (pos, tid) in track_ids.iter().enumerate() {
            let changed = tx.execute(
                "INSERT OR IGNORE INTO playlist_tracks(playlist_id, track_id, position)
                 VALUES (?1, ?2, ?3)",
                params![id, tid, pos as i64],
            )?;
            inserted += changed as u32;
        }
        tx.commit()?;
        Ok(PlaylistDetail {
            id,
            name: clean.to_string(),
            is_smart: false,
            rules: None,
            track_count: inserted,
            updated_at_unix: now,
        })
    }

    pub fn create_smart_playlist(
        &self,
        name: &str,
        spec: &SmartPlaylistSpec,
    ) -> Result<PlaylistDetail, LibraryError> {
        let now = unix_now();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let clean = name.trim();
        let id = format!(
            "smart-{}",
            blake3::hash(format!("{clean}-{nanos}").as_bytes()).to_hex()[..14].to_string()
        );
        let rules_json = serde_json::to_string(spec)?;
        self.conn.execute(
            "INSERT INTO playlists(id, name, is_smart, rules_json, updated_at)
             VALUES (?1, ?2, 1, ?3, ?4)",
            params![id, clean, rules_json, now],
        )?;
        let count = self.eval_smart_tracks(Some(spec))?.len() as u32;
        Ok(PlaylistDetail {
            id,
            name: clean.to_string(),
            is_smart: true,
            rules: Some(spec.clone()),
            track_count: count,
            updated_at_unix: now,
        })
    }

    pub fn delete_playlist(&self, playlist_id: &str) -> Result<(), LibraryError> {
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?1", params![playlist_id])?;
        Ok(())
    }

    pub fn get_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<TrackMeta>, LibraryError> {
        let row: Option<(i64, Option<String>)> = self
            .conn
            .query_row(
                "SELECT is_smart, rules_json FROM playlists WHERE id = ?1",
                params![playlist_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let Some((is_smart_i, rules_json)) = row else {
            return Ok(Vec::new());
        };
        if is_smart_i != 0 {
            let spec: Option<SmartPlaylistSpec> = rules_json
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok());
            return self.eval_smart_tracks(spec.as_ref());
        }

        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.path, t.folder, t.title, t.artist, t.album, t.album_artist,
                    t.track_number, t.disc_number, t.year, t.genre, t.composer,
                    t.duration_ms, t.codec, t.sample_rate_hz, t.bit_depth, t.bitrate_kbps,
                    t.lossless, t.bpm, t.replay_gain_track_db, t.replay_gain_album_db,
                    t.cover_hash, t.sleeve_tint, t.added_at
             FROM playlist_tracks pt
             JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ?1
             ORDER BY pt.position ASC",
        )?;
        let rows = stmt.query_map(params![playlist_id], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn eval_smart_tracks(
        &self,
        spec_opt: Option<&SmartPlaylistSpec>,
    ) -> Result<Vec<TrackMeta>, LibraryError> {
        let default_spec = SmartPlaylistSpec {
            match_all: true,
            rules: Vec::new(),
            limit: None,
        };
        let spec = spec_opt.unwrap_or(&default_spec);
        let (where_sql, params_vec) = compile_smart_where(spec, unix_now());
        let limit_sql = spec
            .limit
            .map(|l| format!(" LIMIT {}", l.min(5000)))
            .unwrap_or_default();
        let sql = format!(
            "SELECT t.id, t.path, t.folder, t.title, t.artist, t.album, t.album_artist,
                    t.track_number, t.disc_number, t.year, t.genre, t.composer,
                    t.duration_ms, t.codec, t.sample_rate_hz, t.bit_depth, t.bitrate_kbps,
                    t.lossless, t.bpm, t.replay_gain_track_db, t.replay_gain_album_db,
                    t.cover_hash, t.sleeve_tint, t.added_at
             FROM tracks t
             WHERE {where_sql}
             ORDER BY t.added_at DESC, t.artist COLLATE NOCASE, t.album COLLATE NOCASE{limit_sql}"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(params_vec), row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_eq_presets(&self) -> Result<Vec<SavedEqPreset>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT name, preamp_db, bands_json, updated_at
             FROM eq_presets
             ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SavedEqPreset {
                name: r.get(0)?,
                preamp_db: r.get(1)?,
                bands_json: r.get(2)?,
                updated_at_unix: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn save_eq_preset(
        &self,
        name: &str,
        preamp_db: f32,
        bands_json: &str,
    ) -> Result<(), LibraryError> {
        self.conn.execute(
            "INSERT INTO eq_presets(name, preamp_db, bands_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(name) DO UPDATE SET
                preamp_db = excluded.preamp_db,
                bands_json = excluded.bands_json,
                updated_at = excluded.updated_at",
            params![name.trim(), preamp_db, bands_json, unix_now()],
        )?;
        Ok(())
    }

    pub fn delete_eq_preset(&self, name: &str) -> Result<(), LibraryError> {
        self.conn
            .execute("DELETE FROM eq_presets WHERE name = ?1", params![name])?;
        Ok(())
    }

    pub fn list_liked_track_ids(&self) -> Result<Vec<String>, LibraryError> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id FROM liked_tracks ORDER BY liked_at DESC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn toggle_track_liked(&self, track_id: &str) -> Result<bool, LibraryError> {
        let exists: Option<String> = self
            .conn
            .query_row(
                "SELECT track_id FROM liked_tracks WHERE track_id = ?1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_some() {
            self.conn
                .execute("DELETE FROM liked_tracks WHERE track_id = ?1", params![track_id])?;
            Ok(false)
        } else {
            self.conn.execute(
                "INSERT INTO liked_tracks(track_id, liked_at) VALUES (?1, ?2)",
                params![track_id, unix_now()],
            )?;
            Ok(true)
        }
    }

    pub fn list_recently_played_tracks(&self, limit: u32) -> Result<Vec<TrackMeta>, LibraryError> {
        let clamped = limit.clamp(1, 200) as i64;
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.path, t.folder, t.title, t.artist, t.album, t.album_artist,
                    t.track_number, t.disc_number, t.year, t.genre, t.composer,
                    t.duration_ms, t.codec, t.sample_rate_hz, t.bit_depth, t.bitrate_kbps,
                    t.lossless, t.bpm, t.replay_gain_track_db, t.replay_gain_album_db,
                    t.cover_hash, t.sleeve_tint, t.added_at
             FROM play_sessions ps
             JOIN tracks t ON t.id = ps.track_id
             GROUP BY t.id
             ORDER BY MAX(ps.started_at_unix) DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![clamped], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_tracks_for_album(
        &self,
        album: &str,
        artist: &str,
    ) -> Result<Vec<TrackMeta>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, folder, title, artist, album, album_artist,
                    track_number, disc_number, year, genre, composer,
                    duration_ms, codec, sample_rate_hz, bit_depth, bitrate_kbps,
                    lossless, bpm, replay_gain_track_db, replay_gain_album_db,
                    cover_hash, sleeve_tint, added_at
             FROM tracks
             WHERE album = ?1 AND COALESCE(album_artist, artist) = ?2
             ORDER BY COALESCE(disc_number, 1), COALESCE(track_number, 0), title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map(params![album, artist], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_tracks_for_artist(&self, artist: &str) -> Result<Vec<TrackMeta>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, folder, title, artist, album, album_artist,
                    track_number, disc_number, year, genre, composer,
                    duration_ms, codec, sample_rate_hz, bit_depth, bitrate_kbps,
                    lossless, bpm, replay_gain_track_db, replay_gain_album_db,
                    cover_hash, sleeve_tint, added_at
             FROM tracks
             WHERE artist = ?1 OR album_artist = ?1
             ORDER BY COALESCE(year, 9999), album COLLATE NOCASE, COALESCE(disc_number, 1), COALESCE(track_number, 0), title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map(params![artist], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn add_track_to_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<(), LibraryError> {
        let is_smart: Option<i64> = self
            .conn
            .query_row(
                "SELECT is_smart FROM playlists WHERE id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .optional()?;
        if is_smart != Some(0) {
            return Ok(());
        }
        let next_pos: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks(playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, track_id, next_pos],
        )?;
        self.conn.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![unix_now(), playlist_id],
        )?;
        Ok(())
    }

    pub fn remove_track_from_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<(), LibraryError> {
        self.conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            params![playlist_id, track_id],
        )?;
        self.conn.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![unix_now(), playlist_id],
        )?;
        Ok(())
    }

    pub fn rename_playlist(&self, playlist_id: &str, name: &str) -> Result<(), LibraryError> {
        let clean = name.trim();
        if clean.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE playlists SET name = ?1, updated_at = ?2 WHERE id = ?3",
            params![clean, unix_now(), playlist_id],
        )?;
        Ok(())
    }
}

fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn upsert_scanned_row(
    tx: &rusqlite::Transaction<'_>,
    item: &ScannedTrack,
) -> Result<usize, LibraryError> {
    let mut covers_cached = 0usize;
    if let Some(ref cov) = item.cover {
        covers_cached += tx.execute(
            "INSERT OR IGNORE INTO covers(hash, mime, data, tint_hex) VALUES (?1, ?2, ?3, ?4)",
            params![cov.hash, cov.mime, cov.data, cov.tint_hex],
        )?;
    }

    let m = &item.meta;
    tx.execute(
        "INSERT INTO tracks(
            id, path, folder, mtime_secs, file_size, title, artist, album, album_artist,
            track_number, disc_number, year, genre, composer, duration_ms, codec,
            sample_rate_hz, bit_depth, bitrate_kbps, lossless, bpm,
            replay_gain_track_db, replay_gain_album_db, cover_hash, sleeve_tint, added_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
            ?10, ?11, ?12, ?13, ?14, ?15, ?16,
            ?17, ?18, ?19, ?20, ?21,
            ?22, ?23, ?24, ?25, ?26
        )
        ON CONFLICT(path) DO UPDATE SET
            folder = excluded.folder,
            mtime_secs = excluded.mtime_secs,
            file_size = excluded.file_size,
            title = excluded.title,
            artist = excluded.artist,
            album = excluded.album,
            album_artist = excluded.album_artist,
            track_number = excluded.track_number,
            disc_number = excluded.disc_number,
            year = excluded.year,
            genre = excluded.genre,
            composer = excluded.composer,
            duration_ms = excluded.duration_ms,
            codec = excluded.codec,
            sample_rate_hz = excluded.sample_rate_hz,
            bit_depth = excluded.bit_depth,
            bitrate_kbps = excluded.bitrate_kbps,
            lossless = excluded.lossless,
            bpm = excluded.bpm,
            replay_gain_track_db = excluded.replay_gain_track_db,
            replay_gain_album_db = excluded.replay_gain_album_db,
            cover_hash = excluded.cover_hash,
            sleeve_tint = excluded.sleeve_tint",
        params![
            m.id,
            m.path,
            m.folder,
            item.mtime_secs,
            item.file_size,
            m.title,
            m.artist,
            m.album,
            m.album_artist,
            m.track_number,
            m.disc_number,
            m.year,
            m.genre,
            m.composer,
            m.duration_ms as i64,
            m.codec,
            m.sample_rate_hz,
            m.bit_depth.map(|v| v as i64),
            m.bitrate_kbps,
            if m.lossless { 1i64 } else { 0i64 },
            m.bpm.map(|v| v as i64),
            m.replay_gain_track_db,
            m.replay_gain_album_db,
            m.cover_hash,
            m.sleeve_tint,
            m.added_at_unix,
        ],
    )?;
    Ok(covers_cached)
}

fn row_to_track(row: &Row<'_>) -> rusqlite::Result<TrackMeta> {
    Ok(TrackMeta {
        id: row.get(0)?,
        path: row.get(1)?,
        folder: row.get(2)?,
        title: row.get(3)?,
        artist: row.get(4)?,
        album: row.get(5)?,
        album_artist: row.get(6)?,
        track_number: row.get::<_, Option<i64>>(7)?.map(|v| v as u32),
        disc_number: row.get::<_, Option<i64>>(8)?.map(|v| v as u32),
        year: row.get::<_, Option<i64>>(9)?.map(|v| v as u16),
        genre: row.get(10)?,
        composer: row.get(11)?,
        duration_ms: row.get::<_, i64>(12)? as u64,
        codec: row.get(13)?,
        sample_rate_hz: row.get::<_, i64>(14)? as u32,
        bit_depth: row.get::<_, Option<i64>>(15)?.map(|v| v as u8),
        bitrate_kbps: row.get::<_, i64>(16)? as u32,
        lossless: row.get::<_, i64>(17)? != 0,
        bpm: row.get::<_, Option<i64>>(18)?.map(|v| v as u16),
        replay_gain_track_db: row.get(19)?,
        replay_gain_album_db: row.get(20)?,
        cover_hash: row.get(21)?,
        sleeve_tint: row.get(22)?,
        added_at_unix: row.get(23)?,
    })
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::ScannedCover;

    fn sample_scanned_track(id: &str, title: &str, artist: &str, album: &str) -> ScannedTrack {
        ScannedTrack {
            meta: TrackMeta {
                id: id.into(),
                path: format!("/music/{artist}/{album}/{title}.flac"),
                folder: format!("/music/{artist}/{album}"),
                title: title.into(),
                artist: artist.into(),
                album: album.into(),
                album_artist: Some(artist.into()),
                track_number: Some(1),
                disc_number: Some(1),
                year: Some(1975),
                genre: Some("Jazz".into()),
                composer: None,
                duration_ms: 274_000,
                codec: "FLAC".into(),
                sample_rate_hz: 96_000,
                bit_depth: Some(24),
                bitrate_kbps: 2810,
                lossless: true,
                bpm: Some(74),
                replay_gain_track_db: Some(-3.2),
                replay_gain_album_db: Some(-3.0),
                cover_hash: Some("cov-1".into()),
                sleeve_tint: Some("#8E7D67".into()),
                added_at_unix: 1_700_000_000,
            },
            mtime_secs: 1_700_000_000,
            file_size: 42_000_000,
            cover: Some(ScannedCover {
                hash: "cov-1".into(),
                mime: "image/png".into(),
                data: vec![1, 2, 3, 4],
                tint_hex: "#8E7D67".into(),
            }),
        }
    }

    #[test]
    fn fts5_search_aggregations_and_waveform_cache_work() {
        let mut db = LibraryDb::open_in_memory().expect("open in-memory db");
        let batch = vec![
            sample_scanned_track("t1", "Köln Part I", "Keith Jarrett", "The Köln Concert"),
            sample_scanned_track("t2", "An Ending (Ascent)", "Brian Eno", "Apollo"),
        ];

        let summary = db
            .upsert_scanned_batch(&batch, &["/music".to_string()])
            .expect("upsert batch");
        assert_eq!(summary.indexed_tracks, 2);
        assert_eq!(summary.covers_cached, 1);

        let hits = db.search_tracks("köl").expect("fts prefix search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "t1");

        let albums = db.list_albums().expect("list albums");
        assert_eq!(albums.len(), 2);

        let artists = db.list_artists().expect("list artists");
        assert_eq!(artists.len(), 2);

        let cover_url = db
            .get_cover_data_url("cov-1")
            .expect("get cover")
            .expect("cover present");
        assert!(cover_url.starts_with("data:image/png;base64,"));

        let peaks = vec![0.2, 0.5, 0.85, 0.4];
        db.save_waveform("t1", &peaks).expect("save waveform");
        let loaded = db.get_waveform("t1").expect("load waveform").expect("exists");
        assert_eq!(loaded, peaks);

        let playlists = db.list_playlists().expect("list default smart playlists");
        assert!(playlists.iter().any(|p| p.id == "smart-hires-lossless"));
        let hires = db
            .get_playlist_tracks("smart-hires-lossless")
            .expect("eval hires smart playlist");
        assert_eq!(hires.len(), 2);

        let custom = db
            .create_static_playlist("Late Evening", &["t2".into(), "t1".into()])
            .expect("create static playlist");
        let custom_tracks = db
            .get_playlist_tracks(&custom.id)
            .expect("get static playlist tracks");
        assert_eq!(custom_tracks.len(), 2);
        assert_eq!(custom_tracks[0].id, "t2");
    }

    #[test]
    fn remove_folder_does_not_delete_sibling_prefix_folders() {
        let mut db = LibraryDb::open_in_memory().expect("open in-memory db");
        let mut t1 = sample_scanned_track("a1", "Track 1", "Artist", "Album");
        t1.meta.path = "C:\\Music\\song1.flac".into();
        t1.meta.folder = "C:\\Music".into();
        let mut t2 = sample_scanned_track("a2", "Track 2", "Artist", "Album");
        t2.meta.path = "C:\\Music2\\song2.flac".into();
        t2.meta.folder = "C:\\Music2".into();
        let mut t3 = sample_scanned_track("a3", "Track 3", "Artist", "Album");
        t3.meta.path = "C:\\Music_extra\\song3.flac".into();
        t3.meta.folder = "C:\\Music_extra".into();

        db.add_folder("C:\\Music").unwrap();
        db.add_folder("C:\\Music2").unwrap();
        db.add_folder("C:\\Music_extra").unwrap();
        db.upsert_scanned_entries(&[t1, t2, t3]).unwrap();

        db.remove_folder("C:\\Music").unwrap();
        let remaining: Vec<String> = db.list_tracks().unwrap().into_iter().map(|t| t.id).collect();
        assert_eq!(remaining, vec!["a2".to_string(), "a3".to_string()]);
    }

    #[test]
    fn likes_album_artist_queries_playlist_editing_and_recently_played_work() {
        let mut db = LibraryDb::open_in_memory().expect("open in-memory db");
        let t1 = sample_scanned_track("t1", "Track One", "Artist A", "Album One");
        let mut t2 = sample_scanned_track("t2", "Track Two", "Artist A", "Album One");
        t2.meta.track_number = Some(2);
        let t3 = sample_scanned_track("t3", "Track Three", "Artist B", "Album Two");
        db.upsert_scanned_entries(&[t1, t2, t3]).unwrap();

        // Likes toggle on/off
        assert!(db.toggle_track_liked("t1").unwrap());
        assert_eq!(db.list_liked_track_ids().unwrap(), vec!["t1".to_string()]);
        assert!(!db.toggle_track_liked("t1").unwrap());
        assert!(db.list_liked_track_ids().unwrap().is_empty());

        // Album & Artist queries
        let album_tracks = db.list_tracks_for_album("Album One", "Artist A").unwrap();
        assert_eq!(
            album_tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["t1", "t2"]
        );
        let artist_tracks = db.list_tracks_for_artist("Artist B").unwrap();
        assert_eq!(
            artist_tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["t3"]
        );

        // Playlist add, remove, rename
        let pl = db.create_static_playlist("Draft", &["t1".into()]).unwrap();
        db.add_track_to_playlist(&pl.id, "t3").unwrap();
        db.rename_playlist(&pl.id, "Renamed").unwrap();
        let renamed = db.list_playlists().unwrap().into_iter().find(|p| p.id == pl.id).unwrap();
        assert_eq!(renamed.name, "Renamed");
        assert_eq!(renamed.track_count, 2);
        db.remove_track_from_playlist(&pl.id, "t1").unwrap();
        let remaining_pl = db.get_playlist_tracks(&pl.id).unwrap();
        assert_eq!(remaining_pl.len(), 1);
        assert_eq!(remaining_pl[0].id, "t3");

        // Recently played distinct ordering
        db.record_play_session(&crate::PlaySession {
            id: "s1".into(),
            track_id: "t1".into(),
            device_id: "dev".into(),
            started_at_unix: 100,
            listened_ms: 10_000,
            completion_ratio: 0.5,
            skipped: false,
        })
        .unwrap();
        db.record_play_session(&crate::PlaySession {
            id: "s2".into(),
            track_id: "t3".into(),
            device_id: "dev".into(),
            started_at_unix: 200,
            listened_ms: 10_000,
            completion_ratio: 0.5,
            skipped: false,
        })
        .unwrap();
        db.record_play_session(&crate::PlaySession {
            id: "s3".into(),
            track_id: "t1".into(),
            device_id: "dev".into(),
            started_at_unix: 300,
            listened_ms: 10_000,
            completion_ratio: 0.5,
            skipped: false,
        })
        .unwrap();
        let recent = db.list_recently_played_tracks(10).unwrap();
        assert_eq!(
            recent.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["t1", "t3"]
        );
    }
}
