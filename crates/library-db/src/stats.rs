use crate::playlists::SmartPlaylistSpec;
use crate::{LibraryDb, LibraryError, ListeningRange, PlaySession};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedEntity {
    pub name: String,
    pub plays: u64,
    pub listened_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedAlbum {
    pub title: String,
    pub artist: String,
    pub plays: u64,
    pub listened_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedTrack {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub plays: u64,
    pub listened_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapDay {
    pub date_label: String,
    pub listened_ms: u64,
    pub plays: u32,
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BucketCount {
    pub label: String,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryHealth {
    pub total_tracks: u64,
    pub lossless_tracks: u64,
    pub lossy_tracks: u64,
    pub lossless_ratio_pct: f32,
    pub codec_breakdown: Vec<BucketCount>,
    pub sample_rate_breakdown: Vec<BucketCount>,
    pub bitrate_breakdown: Vec<BucketCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecapCard {
    pub period_label: String,
    pub period_kind: String,
    pub total_hours: f32,
    pub tracks_played: u64,
    pub top_artist: Option<String>,
    pub top_album: Option<String>,
    pub top_track: Option<String>,
    pub top_genre: Option<String>,
    pub lossless_pct: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningStatsReport {
    pub range: ListeningRange,
    pub total_listened_ms: u64,
    pub tracks_played: u64,
    pub completed_plays: u64,
    pub skipped_plays: u64,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub active_weeks: u32,
    pub peak_hour: u8,
    pub hourly_clock: Vec<u64>,
    pub heatmap_days: Vec<HeatmapDay>,
    pub top_artists: Vec<RankedEntity>,
    pub top_albums: Vec<RankedAlbum>,
    pub top_tracks: Vec<RankedTrack>,
    pub top_genres: Vec<RankedEntity>,
    pub library_health: LibraryHealth,
    pub recaps: Vec<RecapCard>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceIdentity {
    pub device_id: String,
    pub name: String,
    pub platform: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedPeerRecord {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub address: String,
    pub port: u16,
    pub token: String,
    pub paired_at_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTrackHint {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlaylist {
    pub id: String,
    pub name: String,
    pub is_smart: bool,
    pub rules: Option<SmartPlaylistSpec>,
    pub track_ids: Vec<String>,
    pub updated_at_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncBundle {
    pub device_id: String,
    pub generated_at_unix: i64,
    pub playlists: Vec<SyncPlaylist>,
    pub play_sessions: Vec<PlaySession>,
    pub track_hints: Vec<SyncTrackHint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MergeSummary {
    pub playlists_updated: usize,
    pub sessions_inserted: usize,
    pub sessions_skipped: usize,
}

impl LibraryDb {
    pub fn get_or_init_device_identity(&self) -> Result<DeviceIdentity, LibraryError> {
        let existing_id: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = 'device_id'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let existing_name: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = 'device_name'",
                [],
                |r| r.get(0),
            )
            .optional()?;

        let platform = std::env::consts::OS.to_string();
        let device_id = match existing_id {
            Some(id) => id,
            None => {
                let now_ns = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let host = std::env::var("COMPUTERNAME")
                    .or_else(|_| std::env::var("HOSTNAME"))
                    .unwrap_or_else(|_| "plinth-node".into());
                let raw = format!("{platform}-{host}-{now_ns}");
                let id = format!("plinth-{}", &blake3::hash(raw.as_bytes()).to_hex()[..12]);
                self.conn.execute(
                    "INSERT OR REPLACE INTO app_meta(key, value) VALUES ('device_id', ?1)",
                    params![id],
                )?;
                id
            }
        };

        let name = match existing_name {
            Some(n) => n,
            None => {
                let host = std::env::var("COMPUTERNAME")
                    .or_else(|_| std::env::var("HOSTNAME"))
                    .unwrap_or_else(|_| {
                        if cfg!(target_os = "android") {
                            "Plinth Android".into()
                        } else {
                            "Plinth Workstation".into()
                        }
                    });
                self.conn.execute(
                    "INSERT OR REPLACE INTO app_meta(key, value) VALUES ('device_name', ?1)",
                    params![host],
                )?;
                host
            }
        };

        Ok(DeviceIdentity {
            device_id,
            name,
            platform,
        })
    }

    pub fn record_play_session(&self, session: &PlaySession) -> Result<(), LibraryError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO play_sessions(
                id, track_id, device_id, started_at_unix, listened_ms, completion_ratio, skipped
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                session.id,
                session.track_id,
                session.device_id,
                session.started_at_unix,
                session.listened_ms as i64,
                session.completion_ratio,
                if session.skipped { 1i64 } else { 0i64 },
            ],
        )?;
        Ok(())
    }

    pub fn get_listening_stats(
        &self,
        range: ListeningRange,
        tz_offset_secs: i32,
    ) -> Result<ListeningStatsReport, LibraryError> {
        let now_unix = unix_now();
        let cutoff = match range {
            ListeningRange::Today => {
                let local_now = now_unix + tz_offset_secs as i64;
                let day_start_local = local_now.div_euclid(86_400) * 86_400;
                day_start_local - tz_offset_secs as i64
            }
            ListeningRange::Days7 => now_unix.saturating_sub(7 * 86_400),
            ListeningRange::Days30 => now_unix.saturating_sub(30 * 86_400),
            ListeningRange::Year => now_unix.saturating_sub(365 * 86_400),
            ListeningRange::AllTime => 0,
        };

        // Totals & counts in selected range.
        let (total_listened_ms, tracks_played, completed_plays, skipped_plays) =
            self.conn.query_row(
                "SELECT COALESCE(SUM(listened_ms), 0),
                        COUNT(*),
                        COALESCE(SUM(CASE WHEN skipped = 0 THEN 1 ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN skipped = 1 THEN 1 ELSE 0 END), 0)
                 FROM play_sessions
                 WHERE started_at_unix >= ?1",
                params![cutoff],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? as u64,
                        r.get::<_, i64>(1)? as u64,
                        r.get::<_, i64>(2)? as u64,
                        r.get::<_, i64>(3)? as u64,
                    ))
                },
            )?;

        // Top artists / albums / tracks / genres in range.
        let top_artists = self.query_top_artists(cutoff, 8)?;
        let top_albums = self.query_top_albums(cutoff, 8)?;
        let top_tracks = self.query_top_tracks(cutoff, 8)?;
        let top_genres = self.query_top_genres(cutoff, 8)?;

        // 24-hour listening clock & streaks / heatmap across sessions.
        let mut hourly_clock = vec![0u64; 24];
        {
            let mut stmt = self.conn.prepare(
                "SELECT started_at_unix, listened_ms FROM play_sessions WHERE started_at_unix >= ?1",
            )?;
            let rows = stmt.query_map(params![cutoff], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)? as u64))
            })?;
            for row in rows {
                let (ts, ms) = row?;
                let local_ts = ts + tz_offset_secs as i64;
                let hour = local_ts.rem_euclid(86_400) / 3_600;
                hourly_clock[hour as usize] += (ms / 1000).max(1);
            }
        }
        let peak_hour = hourly_clock
            .iter()
            .enumerate()
            .filter(|(_, &v)| v > 0)
            .max_by_key(|(_, &v)| v)
            .map(|(idx, _)| idx as u8)
            .unwrap_or(0);

        // Streaks & 84-day heatmap computed over all sessions.
        let mut day_totals: HashMap<i64, (u64, u32)> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT started_at_unix, listened_ms FROM play_sessions")?;
            let rows = stmt.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)? as u64))
            })?;
            for row in rows {
                let (ts, ms) = row?;
                let local_day = (ts + tz_offset_secs as i64).div_euclid(86_400);
                let entry = day_totals.entry(local_day).or_insert((0, 0));
                entry.0 += ms;
                entry.1 += 1;
            }
        }

        let today_local_day = (now_unix + tz_offset_secs as i64).div_euclid(86_400);
        let (current_streak_days, longest_streak_days, active_weeks) =
            compute_streaks(&day_totals, today_local_day);

        let heatmap_days = build_heatmap(&day_totals, today_local_day, 84);
        let library_health = self.query_library_health()?;
        let recaps = self.build_recap_cards(now_unix, tz_offset_secs)?;

        Ok(ListeningStatsReport {
            range,
            total_listened_ms,
            tracks_played,
            completed_plays,
            skipped_plays,
            current_streak_days,
            longest_streak_days,
            active_weeks,
            peak_hour,
            hourly_clock,
            heatmap_days,
            top_artists,
            top_albums,
            top_tracks,
            top_genres,
            library_health,
            recaps,
        })
    }

    fn query_top_artists(
        &self,
        cutoff: i64,
        limit: i64,
    ) -> Result<Vec<RankedEntity>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT t.artist, COUNT(*) AS plays, COALESCE(SUM(ps.listened_ms), 0) AS ms
             FROM play_sessions ps
             JOIN tracks t ON t.id = ps.track_id
             WHERE ps.started_at_unix >= ?1
             GROUP BY t.artist
             ORDER BY ms DESC, plays DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![cutoff, limit], |r| {
            Ok(RankedEntity {
                name: r.get(0)?,
                plays: r.get::<_, i64>(1)? as u64,
                listened_ms: r.get::<_, i64>(2)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn query_top_albums(&self, cutoff: i64, limit: i64) -> Result<Vec<RankedAlbum>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT t.album, COALESCE(MAX(t.album_artist), MAX(t.artist)),
                    COUNT(*) AS plays, COALESCE(SUM(ps.listened_ms), 0) AS ms
             FROM play_sessions ps
             JOIN tracks t ON t.id = ps.track_id
             WHERE ps.started_at_unix >= ?1
             GROUP BY t.album, COALESCE(t.album_artist, t.artist)
             ORDER BY ms DESC, plays DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![cutoff, limit], |r| {
            Ok(RankedAlbum {
                title: r.get(0)?,
                artist: r.get(1)?,
                plays: r.get::<_, i64>(2)? as u64,
                listened_ms: r.get::<_, i64>(3)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn query_top_tracks(&self, cutoff: i64, limit: i64) -> Result<Vec<RankedTrack>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.title, t.artist, t.album,
                    COUNT(*) AS plays, COALESCE(SUM(ps.listened_ms), 0) AS ms
             FROM play_sessions ps
             JOIN tracks t ON t.id = ps.track_id
             WHERE ps.started_at_unix >= ?1
             GROUP BY t.id
             ORDER BY plays DESC, ms DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![cutoff, limit], |r| {
            Ok(RankedTrack {
                track_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                plays: r.get::<_, i64>(4)? as u64,
                listened_ms: r.get::<_, i64>(5)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn query_top_genres(&self, cutoff: i64, limit: i64) -> Result<Vec<RankedEntity>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT COALESCE(NULLIF(TRIM(t.genre), ''), 'Untagged') AS g,
                    COUNT(*) AS plays, COALESCE(SUM(ps.listened_ms), 0) AS ms
             FROM play_sessions ps
             JOIN tracks t ON t.id = ps.track_id
             WHERE ps.started_at_unix >= ?1
             GROUP BY g
             ORDER BY ms DESC, plays DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![cutoff, limit], |r| {
            Ok(RankedEntity {
                name: r.get(0)?,
                plays: r.get::<_, i64>(1)? as u64,
                listened_ms: r.get::<_, i64>(2)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn query_library_health(&self) -> Result<LibraryHealth, LibraryError> {
        let (total_tracks, lossless_tracks) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(CASE WHEN lossless = 1 THEN 1 ELSE 0 END), 0) FROM tracks",
            [],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
        )?;
        let lossy_tracks = total_tracks.saturating_sub(lossless_tracks);
        let lossless_ratio_pct = if total_tracks > 0 {
            (lossless_tracks as f32 / total_tracks as f32) * 100.0
        } else {
            0.0
        };

        let mut codec_stmt = self
            .conn
            .prepare("SELECT codec, COUNT(*) FROM tracks GROUP BY codec ORDER BY COUNT(*) DESC")?;
        let codec_breakdown = codec_stmt
            .query_map([], |r| {
                Ok(BucketCount {
                    label: r.get(0)?,
                    count: r.get::<_, i64>(1)? as u64,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut sr_stmt = self.conn.prepare(
            "SELECT CASE
                        WHEN sample_rate_hz >= 88200 THEN 'Hi-Res (88.2+ kHz)'
                        WHEN sample_rate_hz >= 48000 THEN 'Studio (48 kHz)'
                        ELSE 'Red Book (<=44.1 kHz)'
                    END AS bucket,
                    COUNT(*)
             FROM tracks
             GROUP BY bucket
             ORDER BY COUNT(*) DESC",
        )?;
        let sample_rate_breakdown = sr_stmt
            .query_map([], |r| {
                Ok(BucketCount {
                    label: r.get(0)?,
                    count: r.get::<_, i64>(1)? as u64,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut br_stmt = self.conn.prepare(
            "SELECT CASE
                        WHEN bitrate_kbps >= 1400 THEN 'Master (>1400k)'
                        WHEN bitrate_kbps >= 700 THEN 'CD Lossless (700-1400k)'
                        WHEN bitrate_kbps >= 256 THEN 'High Lossy (256-699k)'
                        ELSE 'Standard (<256k)'
                    END AS bucket,
                    COUNT(*)
             FROM tracks
             GROUP BY bucket
             ORDER BY COUNT(*) DESC",
        )?;
        let bitrate_breakdown = br_stmt
            .query_map([], |r| {
                Ok(BucketCount {
                    label: r.get(0)?,
                    count: r.get::<_, i64>(1)? as u64,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(LibraryHealth {
            total_tracks,
            lossless_tracks,
            lossy_tracks,
            lossless_ratio_pct,
            codec_breakdown,
            sample_rate_breakdown,
            bitrate_breakdown,
        })
    }

    fn build_recap_cards(
        &self,
        now_unix: i64,
        tz_offset_secs: i32,
    ) -> Result<Vec<RecapCard>, LibraryError> {
        let local_day = (now_unix + tz_offset_secs as i64).div_euclid(86_400);
        let (year, month, _) = civil_from_days(local_day);
        let month_start_day = days_from_civil(year, month, 1);
        let year_start_day = days_from_civil(year, 1, 1);

        let month_cutoff = month_start_day * 86_400 - tz_offset_secs as i64;
        let year_cutoff = year_start_day * 86_400 - tz_offset_secs as i64;

        let month_label = format!("{} {year}", month_name(month));
        let year_label = format!("{year} Annual Ledger");

        Ok(vec![
            self.compute_recap(month_cutoff, &month_label, "month")?,
            self.compute_recap(year_cutoff, &year_label, "year")?,
        ])
    }

    fn compute_recap(
        &self,
        cutoff: i64,
        label: &str,
        kind: &str,
    ) -> Result<RecapCard, LibraryError> {
        let (ms, plays, lossless_plays) = self.conn.query_row(
            "SELECT COALESCE(SUM(ps.listened_ms), 0),
                    COUNT(*),
                    COALESCE(SUM(CASE WHEN t.lossless = 1 THEN 1 ELSE 0 END), 0)
             FROM play_sessions ps
             JOIN tracks t ON t.id = ps.track_id
             WHERE ps.started_at_unix >= ?1",
            params![cutoff],
            |r| {
                Ok((
                    r.get::<_, i64>(0)? as u64,
                    r.get::<_, i64>(1)? as u64,
                    r.get::<_, i64>(2)? as u64,
                ))
            },
        )?;

        let top_artist = self
            .query_top_artists(cutoff, 1)?
            .into_iter()
            .next()
            .map(|e| e.name);
        let top_album = self
            .query_top_albums(cutoff, 1)?
            .into_iter()
            .next()
            .map(|a| a.title);
        let top_track = self
            .query_top_tracks(cutoff, 1)?
            .into_iter()
            .next()
            .map(|t| t.title);
        let top_genre = self
            .query_top_genres(cutoff, 1)?
            .into_iter()
            .next()
            .map(|g| g.name);
        let lossless_pct = if plays > 0 {
            (lossless_plays as f32 / plays as f32) * 100.0
        } else {
            0.0
        };

        Ok(RecapCard {
            period_label: label.to_string(),
            period_kind: kind.to_string(),
            total_hours: (ms as f32 / 3_600_000.0),
            tracks_played: plays,
            top_artist,
            top_album,
            top_track,
            top_genre,
            lossless_pct,
        })
    }

    // --- Phase 5: Paired Peers & Conflict-Free LWW / Set-Union Sync ---

    pub fn upsert_paired_peer(&self, peer: &PairedPeerRecord) -> Result<(), LibraryError> {
        self.conn.execute(
            "INSERT INTO paired_peers(device_id, name, platform, address, port, token, paired_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(device_id) DO UPDATE SET
                name = excluded.name,
                platform = excluded.platform,
                address = excluded.address,
                port = excluded.port,
                token = excluded.token,
                paired_at = excluded.paired_at",
            params![
                peer.device_id,
                peer.name,
                peer.platform,
                peer.address,
                peer.port as i64,
                peer.token,
                peer.paired_at_unix,
            ],
        )?;
        Ok(())
    }

    pub fn list_paired_peers(&self) -> Result<Vec<PairedPeerRecord>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT device_id, name, platform, address, port, token, paired_at
             FROM paired_peers
             ORDER BY paired_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PairedPeerRecord {
                device_id: r.get(0)?,
                name: r.get(1)?,
                platform: r.get(2)?,
                address: r.get(3)?,
                port: r.get::<_, i64>(4)? as u16,
                token: r.get(5)?,
                paired_at_unix: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_paired_peer(&self, device_id: &str) -> Result<Option<PairedPeerRecord>, LibraryError> {
        self.conn
            .query_row(
                "SELECT device_id, name, platform, address, port, token, paired_at
                 FROM paired_peers WHERE device_id = ?1",
                params![device_id],
                |r| {
                    Ok(PairedPeerRecord {
                        device_id: r.get(0)?,
                        name: r.get(1)?,
                        platform: r.get(2)?,
                        address: r.get(3)?,
                        port: r.get::<_, i64>(4)? as u16,
                        token: r.get(5)?,
                        paired_at_unix: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn verify_peer_token(&self, token: &str) -> Result<Option<PairedPeerRecord>, LibraryError> {
        self.conn
            .query_row(
                "SELECT device_id, name, platform, address, port, token, paired_at
                 FROM paired_peers WHERE token = ?1",
                params![token],
                |r| {
                    Ok(PairedPeerRecord {
                        device_id: r.get(0)?,
                        name: r.get(1)?,
                        platform: r.get(2)?,
                        address: r.get(3)?,
                        port: r.get::<_, i64>(4)? as u16,
                        token: r.get(5)?,
                        paired_at_unix: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn remove_paired_peer(&self, device_id: &str) -> Result<(), LibraryError> {
        self.conn
            .execute("DELETE FROM paired_peers WHERE device_id = ?1", params![device_id])?;
        Ok(())
    }

    pub fn export_sync_bundle(&self) -> Result<SyncBundle, LibraryError> {
        let ident = self.get_or_init_device_identity()?;
        let mut playlists = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT id, name, is_smart, rules_json, updated_at FROM playlists",
            )?;
            let rows: Vec<(String, String, i64, Option<String>, i64)> = stmt
                .query_map([], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;

            for (id, name, is_smart_i, rules_json, updated_at_unix) in rows {
                let is_smart = is_smart_i != 0;
                let rules: Option<SmartPlaylistSpec> =
                    rules_json.as_deref().and_then(|s| serde_json::from_str(s).ok());
                let mut track_ids = Vec::new();
                if !is_smart {
                    let mut pt_stmt = self.conn.prepare(
                        "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC",
                    )?;
                    track_ids = pt_stmt
                        .query_map(params![id], |r| r.get::<_, String>(0))?
                        .collect::<Result<Vec<_>, _>>()?;
                }
                playlists.push(SyncPlaylist {
                    id,
                    name,
                    is_smart,
                    rules,
                    track_ids,
                    updated_at_unix,
                });
            }
        }

        let play_sessions = {
            let mut stmt = self.conn.prepare(
                "SELECT id, track_id, device_id, started_at_unix, listened_ms, completion_ratio, skipped
                 FROM play_sessions",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(PlaySession {
                        id: r.get(0)?,
                        track_id: r.get(1)?,
                        device_id: r.get(2)?,
                        started_at_unix: r.get(3)?,
                        listened_ms: r.get::<_, i64>(4)? as u64,
                        completion_ratio: r.get(5)?,
                        skipped: r.get::<_, i64>(6)? != 0,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let track_hints = {
            let mut stmt = self
                .conn
                .prepare("SELECT id, title, artist, album FROM tracks")?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(SyncTrackHint {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        artist: r.get(2)?,
                        album: r.get(3)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        Ok(SyncBundle {
            device_id: ident.device_id,
            generated_at_unix: unix_now(),
            playlists,
            play_sessions,
            track_hints,
        })
    }

    pub fn merge_sync_bundle(&mut self, incoming: &SyncBundle) -> Result<MergeSummary, LibraryError> {
        let mut hint_map: HashMap<&str, &SyncTrackHint> = HashMap::new();
        for h in &incoming.track_hints {
            hint_map.insert(h.id.as_str(), h);
        }

        // Build local (title, artist, album) -> local track_id lookup for cross-device matching.
        let mut local_by_id: BTreeSet<String> = BTreeSet::new();
        let mut local_by_meta: HashMap<(String, String, String), String> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, title, artist, album FROM tracks")?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            for row in rows {
                let (id, title, artist, album) = row?;
                local_by_id.insert(id.clone());
                local_by_meta.insert(
                    (
                        title.to_ascii_lowercase(),
                        artist.to_ascii_lowercase(),
                        album.to_ascii_lowercase(),
                    ),
                    id,
                );
            }
        }

        let resolve_local_track = |remote_id: &str| -> Option<String> {
            if local_by_id.contains(remote_id) {
                return Some(remote_id.to_string());
            }
            let h = hint_map.get(remote_id)?;
            local_by_meta
                .get(&(
                    h.title.to_ascii_lowercase(),
                    h.artist.to_ascii_lowercase(),
                    h.album.to_ascii_lowercase(),
                ))
                .cloned()
        };

        let tx = self.conn.transaction()?;
        let mut summary = MergeSummary::default();
        // A peer must not be able to pin a playlist forever with a far-future timestamp.
        let max_ts = unix_now().saturating_add(86_400);

        // Conflict-free LWW merge for playlists based on updated_at_unix.
        for pl in &incoming.playlists {
            let remote_updated = pl.updated_at_unix.min(max_ts);
            let local_updated: Option<i64> = tx
                .query_row(
                    "SELECT updated_at FROM playlists WHERE id = ?1",
                    params![pl.id],
                    |r| r.get(0),
                )
                .optional()?;

            if local_updated.map(|u| remote_updated > u).unwrap_or(true) {
                let rules_json = pl
                    .rules
                    .as_ref()
                    .and_then(|r| serde_json::to_string(r).ok());
                tx.execute(
                    "INSERT INTO playlists(id, name, is_smart, rules_json, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(id) DO UPDATE SET
                        name = excluded.name,
                        is_smart = excluded.is_smart,
                        rules_json = excluded.rules_json,
                        updated_at = excluded.updated_at",
                    params![
                        pl.id,
                        pl.name,
                        if pl.is_smart { 1i64 } else { 0i64 },
                        rules_json,
                        remote_updated,
                    ],
                )?;

                if !pl.is_smart {
                    tx.execute(
                        "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
                        params![pl.id],
                    )?;
                    let mut pos = 0i64;
                    for tid in &pl.track_ids {
                        if let Some(local_tid) = resolve_local_track(tid) {
                            tx.execute(
                                "INSERT OR IGNORE INTO playlist_tracks(playlist_id, track_id, position)
                                 VALUES (?1, ?2, ?3)",
                                params![pl.id, local_tid, pos],
                            )?;
                            pos += 1;
                        }
                    }
                }
                summary.playlists_updated += 1;
            }
        }

        // Idempotent set-union for play sessions.
        for sess in &incoming.play_sessions {
            if let Some(local_tid) = resolve_local_track(&sess.track_id) {
                let inserted = tx.execute(
                    "INSERT OR IGNORE INTO play_sessions(
                        id, track_id, device_id, started_at_unix, listened_ms, completion_ratio, skipped
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        sess.id,
                        local_tid,
                        sess.device_id,
                        sess.started_at_unix,
                        sess.listened_ms as i64,
                        sess.completion_ratio,
                        if sess.skipped { 1i64 } else { 0i64 },
                    ],
                )?;
                summary.sessions_inserted += inserted;
            } else {
                summary.sessions_skipped += 1;
            }
        }

        tx.commit()?;
        Ok(summary)
    }
}

fn compute_streaks(day_totals: &HashMap<i64, (u64, u32)>, today_day: i64) -> (u32, u32, u32) {
    if day_totals.is_empty() {
        return (0, 0, 0);
    }

    let mut days: Vec<i64> = day_totals.keys().copied().collect();
    days.sort_unstable();

    let mut longest = 1u32;
    let mut run = 1u32;
    for win in days.windows(2) {
        if win[1] == win[0] + 1 {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 1;
        }
    }

    let mut current = 0u32;
    let mut probe = if day_totals.contains_key(&today_day) {
        today_day
    } else {
        today_day - 1
    };
    while day_totals.contains_key(&probe) {
        current += 1;
        probe -= 1;
    }

    let weeks: BTreeSet<i64> = days.iter().map(|d| d.div_euclid(7)).collect();
    (current, longest, weeks.len() as u32)
}

fn build_heatmap(
    day_totals: &HashMap<i64, (u64, u32)>,
    today_day: i64,
    num_days: i64,
) -> Vec<HeatmapDay> {
    let start_day = today_day - num_days + 1;
    let max_ms = (start_day..=today_day)
        .filter_map(|d| day_totals.get(&d).map(|(ms, _)| *ms))
        .max()
        .unwrap_or(1)
        .max(1);

    (start_day..=today_day)
        .map(|d| {
            let (ms, plays) = day_totals.get(&d).copied().unwrap_or((0, 0));
            let level = if ms == 0 {
                0
            } else {
                let ratio = ms as f32 / max_ms as f32;
                if ratio > 0.75 {
                    4
                } else if ratio > 0.45 {
                    3
                } else if ratio > 0.18 {
                    2
                } else {
                    1
                }
            };
            let (y, m, day) = civil_from_days(d);
            HeatmapDay {
                date_label: format!("{y:04}-{m:02}-{day:02}"),
                listened_ms: ms,
                plays,
                level,
            }
        })
        .collect()
}

/// Howard Hinnant civil calendar conversion from Unix day count.
fn civil_from_days(z_in: i64) -> (i64, u32, u32) {
    let z = z_in + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

fn days_from_civil(y_in: i64, m: u32, d: u32) -> i64 {
    let y = y_in - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m_i = m as i64;
    let doy = (153 * (m_i + if m_i > 2 { -3 } else { 9 }) as u64 + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn month_name(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Month",
    }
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
    use crate::scanner::ScannedTrack;
    use crate::TrackMeta;

    fn seed_track(db: &mut LibraryDb, id: &str, title: &str, artist: &str, album: &str) {
        let trk = ScannedTrack {
            meta: TrackMeta {
                id: id.into(),
                path: format!("/music/{title}.flac"),
                folder: "/music".into(),
                title: title.into(),
                artist: artist.into(),
                album: album.into(),
                album_artist: None,
                track_number: Some(1),
                disc_number: Some(1),
                year: Some(1975),
                genre: Some("Jazz".into()),
                composer: None,
                duration_ms: 240_000,
                codec: "FLAC".into(),
                sample_rate_hz: 96_000,
                bit_depth: Some(24),
                bitrate_kbps: 2400,
                lossless: true,
                bpm: None,
                replay_gain_track_db: None,
                replay_gain_album_db: None,
                cover_hash: None,
                sleeve_tint: None,
                added_at_unix: unix_now(),
            },
            mtime_secs: 0,
            file_size: 1000,
            cover: None,
        };
        db.upsert_scanned_batch(&[trk], &["/music".into()]).unwrap();
    }

    #[test]
    fn stats_report_computes_streaks_clock_health_and_recaps() {
        let mut db = LibraryDb::open_in_memory().unwrap();
        seed_track(&mut db, "t1", "Part I", "Keith Jarrett", "Köln");

        let now = unix_now();
        for d in 0..3 {
            db.record_play_session(&PlaySession {
                id: format!("s-{d}"),
                track_id: "t1".into(),
                device_id: "win-1".into(),
                started_at_unix: now - d * 86_400,
                listened_ms: 180_000,
                completion_ratio: 0.75,
                skipped: false,
            })
            .unwrap();
        }

        let report = db.get_listening_stats(ListeningRange::Days30, 0).unwrap();
        assert_eq!(report.tracks_played, 3);
        assert_eq!(report.completed_plays, 3);
        assert_eq!(report.total_listened_ms, 540_000);
        assert!(report.current_streak_days >= 3);
        assert_eq!(report.heatmap_days.len(), 84);
        assert_eq!(report.hourly_clock.len(), 24);
        assert_eq!(report.top_artists[0].name, "Keith Jarrett");
        assert_eq!(report.library_health.lossless_tracks, 1);
        assert_eq!(report.recaps.len(), 2);
    }

    #[test]
    fn sync_bundle_lww_and_session_set_union_merge_cleanly() {
        let mut db_a = LibraryDb::open_in_memory().unwrap();
        let mut db_b = LibraryDb::open_in_memory().unwrap();
        seed_track(&mut db_a, "ta-1", "Ascent", "Brian Eno", "Apollo");
        seed_track(&mut db_b, "tb-1", "Ascent", "Brian Eno", "Apollo");

        db_a.create_static_playlist("Desk Mix", &["ta-1".into()])
            .unwrap();
        db_a.record_play_session(&PlaySession {
            id: "sess-a1".into(),
            track_id: "ta-1".into(),
            device_id: "dev-a".into(),
            started_at_unix: unix_now(),
            listened_ms: 120_000,
            completion_ratio: 0.5,
            skipped: false,
        })
        .unwrap();

        let bundle = db_a.export_sync_bundle().unwrap();
        let merge1 = db_b.merge_sync_bundle(&bundle).unwrap();
        assert!(merge1.playlists_updated >= 1);
        assert_eq!(merge1.sessions_inserted, 1);

        // Idempotent second merge inserts 0 duplicate sessions.
        let merge2 = db_b.merge_sync_bundle(&bundle).unwrap();
        assert_eq!(merge2.sessions_inserted, 0);
    }
}
