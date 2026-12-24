use crate::state::{
    AppState, QueueSnapshot, RepeatMode, SleepTimerSpec, SleepTimerState, SleepTimerStatus,
};
use audio_core::{
    built_in_eq_presets, extract_waveform_peaks, EqBand, EqConfig, EqPreset, PlaybackSnapshot,
    ReplayGainMode, SpeedPitchMode,
};
use lan_sync::{LanPeer, RemoteTrackInfo, SyncNodeInfo};
use library_db::{
    clean_query_from_track, enrich_scanned_track, fetch_online_lyrics, find_sidecar_lrc,
    import_sidecar_lyrics, is_importable_lyrics_file, is_lyrics_file, is_supported_audio,
    load_track_lyrics, needs_online_enrichment, parse_audio_file, save_sidecar_lyrics_text,
    search_online_metadata as lookup_online_metadata, write_track_tags, AlbumSummary,
    ArtistSummary, FolderSummary, ListeningRange, ListeningStatsReport, MergeSummary,
    OnlineMetadataMatch, PlaylistDetail, ScanResult, ScannedTrack, SmartPlaylistSpec,
    TrackLyrics, TrackMeta, TrackTagUpdate,
};
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub app_name: &'static str,
    pub version: &'static str,
    pub target_os: &'static str,
    pub default_speed_pitch_mode: SpeedPitchMode,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgressPayload {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformReadyPayload {
    pub track_id: String,
    pub peaks: Vec<f32>,
}

#[tauri::command]
pub fn get_app_status() -> AppStatus {
    AppStatus {
        app_name: "Plinth",
        version: env!("CARGO_PKG_VERSION"),
        target_os: std::env::consts::OS,
        default_speed_pitch_mode: SpeedPitchMode::Varispeed,
    }
}

#[tauri::command]
pub fn add_music_folder(state: State<'_, AppState>, path: String) -> Result<Vec<String>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.add_folder(&path).map_err(|e| e.to_string())?;
    db.list_folders().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_music_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<String>, String> {
    let folders = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.remove_folder(&path).map_err(|e| e.to_string())?;
        db.list_folders().map_err(|e| e.to_string())?
    };
    state.sync_preload_next();
    if let Ok(qs) = state.queue_snapshot() {
        let _ = app.emit("plinth://queue", &qs);
    }
    Ok(folders)
}

#[tauri::command]
pub fn list_music_folders(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_folders().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn scan_library(app: AppHandle, state: State<'_, AppState>) -> Result<ScanResult, String> {
    let folders = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.list_folders().map_err(|e| e.to_string())?
    };

    let app_clone = app.clone();
    let scanned = tauri::async_runtime::spawn_blocking(move || {
        library_db::scan_folders(&folders, move |done, total| {
            let _ = app_clone.emit("plinth://scan-progress", ScanProgressPayload { done, total });
        })
    })
    .await
    .map_err(|e| e.to_string())?;

    let active_folders = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.list_folders().map_err(|e| e.to_string())?
    };

    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.upsert_scanned_batch(&scanned, &active_folders)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_tracks(state: State<'_, AppState>) -> Result<Vec<TrackMeta>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_tracks().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_tracks(state: State<'_, AppState>, query: String) -> Result<Vec<TrackMeta>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.search_tracks(&query).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_albums(state: State<'_, AppState>) -> Result<Vec<AlbumSummary>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_albums().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_artists(state: State<'_, AppState>) -> Result<Vec<ArtistSummary>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_artists().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_folder_summaries(state: State<'_, AppState>) -> Result<Vec<FolderSummary>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_folder_summaries().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_cover_data_url(
    state: State<'_, AppState>,
    cover_hash: String,
) -> Result<Option<String>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_cover_data_url(&cover_hash).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_waveform(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
) -> Result<Option<Vec<f32>>, String> {
    let (cached, path_opt) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let wf = db.get_waveform(&track_id).map_err(|e| e.to_string())?;
        let trk = db.get_track(&track_id).map_err(|e| e.to_string())?;
        (wf, trk.map(|t| t.path))
    };

    if cached.is_some() {
        return Ok(cached);
    }

    if let Some(path) = path_opt {
        tauri::async_runtime::spawn_blocking(move || {
            if let Ok(peaks) = extract_waveform_peaks(Path::new(&path), 88) {
                if let Some(st) = app.try_state::<AppState>() {
                    if let Ok(db) = st.db.lock() {
                        let _ = db.save_waveform(&track_id, &peaks);
                    }
                }
                let _ = app.emit(
                    "plinth://waveform-ready",
                    WaveformReadyPayload { track_id, peaks },
                );
            }
        });
    }

    Ok(None)
}

#[tauri::command]
pub fn play_track(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
    replace_queue_from_library: Option<bool>,
) -> Result<PlaybackSnapshot, String> {
    if replace_queue_from_library.unwrap_or(false) {
        let ids: Vec<String> = {
            let db = state.db.lock().map_err(|e| e.to_string())?;
            db.list_tracks()
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|t| t.id)
                .collect()
        };
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_from_library(ids, &track_id);
    } else {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        if let Some(pos) = q.items.iter().position(|id| id == &track_id) {
            q.current_index = Some(pos);
        } else {
            q.items.push(track_id.clone());
            q.current_index = Some(q.items.len() - 1);
        }
    }

    let snap = state.play_track_id(&app, &track_id)?;
    if let Ok(qs) = state.queue_snapshot() {
        let _ = app.emit("plinth://queue", &qs);
    }
    Ok(snap)
}

#[tauri::command]
pub fn toggle_play(app: AppHandle, state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let snap_before = state.engine.snapshot();
    if snap_before.track_id.is_none() {
        let current_or_first = {
            let q = state.queue.lock().map_err(|e| e.to_string())?;
            q.current_id().map(str::to_string)
        };
        if let Some(id) = current_or_first {
            return state.play_track_id(&app, &id);
        }
        return Ok(snap_before);
    }

    state.engine.toggle_play();
    let snap = state.engine.snapshot();
    state.sync_media_controls(&snap, None);
    let _ = app.emit("plinth://playback", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn seek_ms(app: AppHandle, state: State<'_, AppState>, ms: u64) -> Result<PlaybackSnapshot, String> {
    state.engine.seek_ms(ms);
    let snap = state.engine.snapshot();
    state.sync_media_controls(&snap, None);
    let _ = app.emit("plinth://playback", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn next_track(app: AppHandle, state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let next_id = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.advance_next()
    };
    if let Some(id) = next_id {
        let snap = state.play_track_id(&app, &id)?;
        if let Ok(qs) = state.queue_snapshot() {
            let _ = app.emit("plinth://queue", &qs);
        }
        Ok(snap)
    } else {
        Ok(state.engine.snapshot())
    }
}

#[tauri::command]
pub fn prev_track(app: AppHandle, state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let snap = state.engine.snapshot();
    if snap.position_ms > 4000 {
        state.engine.seek_ms(0);
        let updated = state.engine.snapshot();
        state.sync_media_controls(&updated, None);
        let _ = app.emit("plinth://playback", &updated);
        return Ok(updated);
    }
    let prev_id = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.step_prev()
    };
    if let Some(id) = prev_id {
        let updated = state.play_track_id(&app, &id)?;
        if let Ok(qs) = state.queue_snapshot() {
            let _ = app.emit("plinth://queue", &qs);
        }
        Ok(updated)
    } else {
        Ok(snap)
    }
}

#[tauri::command]
pub fn set_volume_db(state: State<'_, AppState>, db: f32) -> Result<PlaybackSnapshot, String> {
    state.engine.set_volume_db(db);
    Ok(state.engine.snapshot())
}

#[tauri::command]
pub fn set_muted(state: State<'_, AppState>, muted: bool) -> Result<PlaybackSnapshot, String> {
    state.engine.set_muted(muted);
    Ok(state.engine.snapshot())
}

#[tauri::command]
pub fn set_speed(state: State<'_, AppState>, speed: f32) -> Result<PlaybackSnapshot, String> {
    state.engine.set_speed(speed);
    Ok(state.engine.snapshot())
}

#[tauri::command]
pub fn set_speed_pitch_mode(
    state: State<'_, AppState>,
    mode: SpeedPitchMode,
) -> Result<PlaybackSnapshot, String> {
    state.engine.set_speed_pitch_mode(mode);
    Ok(state.engine.snapshot())
}

#[tauri::command]
pub fn set_shuffle(
    app: AppHandle,
    state: State<'_, AppState>,
    shuffle: bool,
) -> Result<QueueSnapshot, String> {
    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.shuffle = shuffle;
    }
    state.sync_preload_next();
    let qs = state.queue_snapshot()?;
    let _ = app.emit("plinth://queue", &qs);
    Ok(qs)
}

#[tauri::command]
pub fn set_repeat_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: RepeatMode,
) -> Result<QueueSnapshot, String> {
    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.repeat_mode = mode;
    }
    state.sync_preload_next();
    let qs = state.queue_snapshot()?;
    let _ = app.emit("plinth://queue", &qs);
    Ok(qs)
}

#[tauri::command]
pub fn get_playback_state(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    Ok(state.engine.snapshot())
}

#[tauri::command]
pub fn get_queue(state: State<'_, AppState>) -> Result<QueueSnapshot, String> {
    state.queue_snapshot()
}

#[tauri::command]
pub fn queue_play_next(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
) -> Result<QueueSnapshot, String> {
    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.play_next(track_id);
    }
    state.sync_preload_next();
    let qs = state.queue_snapshot()?;
    let _ = app.emit("plinth://queue", &qs);
    Ok(qs)
}

#[tauri::command]
pub fn queue_add(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
) -> Result<QueueSnapshot, String> {
    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.add(track_id);
    }
    state.sync_preload_next();
    let qs = state.queue_snapshot()?;
    let _ = app.emit("plinth://queue", &qs);
    Ok(qs)
}

#[tauri::command]
pub fn queue_reorder(
    app: AppHandle,
    state: State<'_, AppState>,
    from: usize,
    to: usize,
) -> Result<QueueSnapshot, String> {
    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.reorder(from, to);
    }
    state.sync_preload_next();
    let qs = state.queue_snapshot()?;
    let _ = app.emit("plinth://queue", &qs);
    Ok(qs)
}

#[tauri::command]
pub fn queue_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    index: usize,
) -> Result<QueueSnapshot, String> {
    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.remove(index);
    }
    state.sync_preload_next();
    let qs = state.queue_snapshot()?;
    let _ = app.emit("plinth://queue", &qs);
    Ok(qs)
}

#[tauri::command]
pub fn get_eq_config(state: State<'_, AppState>) -> Result<EqConfig, String> {
    Ok(state.engine.eq_config())
}

#[tauri::command]
pub fn set_eq_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: EqConfig,
) -> Result<EqConfig, String> {
    state.engine.set_eq_config(config.clone());
    let snap = state.engine.snapshot();
    let _ = app.emit("plinth://playback", &snap);
    Ok(config)
}

#[tauri::command]
pub fn list_eq_presets(state: State<'_, AppState>) -> Result<Vec<EqPreset>, String> {
    let mut all = built_in_eq_presets();
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let custom = db.list_eq_presets().map_err(|e| e.to_string())?;
    for c in custom {
        let bands: Vec<EqBand> = serde_json::from_str(&c.bands_json).unwrap_or_default();
        if !bands.is_empty() {
            all.push(EqPreset {
                name: c.name,
                preamp_db: c.preamp_db,
                bands,
                built_in: false,
            });
        }
    }
    Ok(all)
}

#[tauri::command]
pub fn save_eq_preset(
    state: State<'_, AppState>,
    name: String,
    preamp_db: f32,
    bands: Vec<EqBand>,
) -> Result<Vec<EqPreset>, String> {
    let bands_json = serde_json::to_string(&bands).map_err(|e| e.to_string())?;
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.save_eq_preset(&name, preamp_db, &bands_json)
            .map_err(|e| e.to_string())?;
    }
    list_eq_presets(state)
}

#[tauri::command]
pub fn delete_eq_preset(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<EqPreset>, String> {
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.delete_eq_preset(&name).map_err(|e| e.to_string())?;
    }
    list_eq_presets(state)
}

#[tauri::command]
pub fn set_replay_gain_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: ReplayGainMode,
) -> Result<PlaybackSnapshot, String> {
    state.engine.set_replay_gain_mode(mode);
    let snap = state.engine.snapshot();
    let _ = app.emit("plinth://playback", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn set_crossfade_ms(
    app: AppHandle,
    state: State<'_, AppState>,
    ms: u32,
) -> Result<PlaybackSnapshot, String> {
    state.engine.set_crossfade_ms(ms);
    let snap = state.engine.snapshot();
    let _ = app.emit("plinth://playback", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn set_pitch_semitones(
    app: AppHandle,
    state: State<'_, AppState>,
    semitones: f32,
) -> Result<PlaybackSnapshot, String> {
    state.engine.set_pitch_semitones(semitones);
    let snap = state.engine.snapshot();
    let _ = app.emit("plinth://playback", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn set_sleep_timer(
    app: AppHandle,
    state: State<'_, AppState>,
    spec: SleepTimerSpec,
) -> Result<SleepTimerStatus, String> {
    let status = {
        let mut guard = state.sleep_timer.lock().map_err(|e| e.to_string())?;
        *guard = SleepTimerState::from_spec(spec);
        guard.to_status()
    };
    state.sync_preload_next();
    let _ = app.emit("plinth://sleep-timer", &status);
    Ok(status)
}

#[tauri::command]
pub fn get_sleep_timer(state: State<'_, AppState>) -> Result<SleepTimerStatus, String> {
    let guard = state.sleep_timer.lock().map_err(|e| e.to_string())?;
    Ok(guard.to_status())
}

#[tauri::command]
pub fn get_track_lyrics(state: State<'_, AppState>, track_id: String) -> Result<TrackLyrics, String> {
    let path = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_track(&track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("track not found: {track_id}"))?
            .path
    };
    Ok(load_track_lyrics(Path::new(&path)))
}

#[tauri::command]
pub fn import_track_lyrics(
    state: State<'_, AppState>,
    track_id: String,
    lyrics_path: String,
) -> Result<TrackLyrics, String> {
    let src = Path::new(&lyrics_path);
    if !is_importable_lyrics_file(src) {
        return Err("lyrics file must have a .lrc or .txt extension".into());
    }
    let path = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_track(&track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("track not found: {track_id}"))?
            .path
    };
    import_sidecar_lyrics(src, Path::new(&path)).map_err(|e| e.to_string())
}

fn fetch_and_save_lyrics_for_meta(meta: &TrackMeta) -> Result<Option<TrackLyrics>, String> {
    let matched = fetch_online_lyrics(
        &meta.title,
        &meta.artist,
        Some(&meta.album),
        Some(meta.duration_ms),
    )
    .map_err(|e| e.to_string())?;
    let Some(m) = matched else {
        return Ok(None);
    };
    let content = m.synced_lyrics.or(m.plain_lyrics);
    let Some(text) = content.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };
    let saved = save_sidecar_lyrics_text(Path::new(&meta.path), &text).map_err(|e| e.to_string())?;
    Ok(Some(saved))
}

#[tauri::command]
pub async fn fetch_track_lyrics_online(
    state: State<'_, AppState>,
    track_id: String,
) -> Result<TrackLyrics, String> {
    let track = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_track(&track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("track not found: {track_id}"))?
    };

    let title = track.title.clone();
    let artist = track.artist.clone();
    let fetched = tauri::async_runtime::spawn_blocking(move || fetch_and_save_lyrics_for_meta(&track))
        .await
        .map_err(|e| e.to_string())??;

    fetched.ok_or_else(|| format!("No online lyrics found for \"{title}\" — {artist}"))
}

#[tauri::command]
pub fn update_track_tags(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
    patch: TrackTagUpdate,
) -> Result<TrackMeta, String> {
    let path = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_track(&track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("track not found: {track_id}"))?
            .path
    };
    let scanned = write_track_tags(Path::new(&path), &patch).map_err(|e| e.to_string())?;
    let updated = {
        let mut db = state.db.lock().map_err(|e| e.to_string())?;
        db.upsert_single_scanned_track(&scanned)
            .map_err(|e| e.to_string())?
    };
    let snap = state.engine.snapshot();
    if snap.track_id.as_deref() == Some(updated.id.as_str()) {
        state.sync_media_controls(&snap, Some(&updated));
    }
    if let Ok(qs) = state.queue_snapshot() {
        let _ = app.emit("plinth://queue", &qs);
    }
    Ok(updated)
}

#[tauri::command]
pub fn list_playlists(state: State<'_, AppState>) -> Result<Vec<PlaylistDetail>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<TrackMeta>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_playlist_tracks(&playlist_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_static_playlist(
    state: State<'_, AppState>,
    name: String,
    track_ids: Vec<String>,
) -> Result<PlaylistDetail, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.create_static_playlist(&name, &track_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_queue_as_playlist(
    state: State<'_, AppState>,
    name: String,
) -> Result<PlaylistDetail, String> {
    let ids = {
        let q = state.queue.lock().map_err(|e| e.to_string())?;
        q.items.clone()
    };
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.create_static_playlist(&name, &ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_smart_playlist(
    state: State<'_, AppState>,
    name: String,
    spec: SmartPlaylistSpec,
) -> Result<PlaylistDetail, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.create_smart_playlist(&name, &spec)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_playlist(state: State<'_, AppState>, playlist_id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_playlist(&playlist_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_tracks_in_folder(
    state: State<'_, AppState>,
    folder: String,
) -> Result<Vec<TrackMeta>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_tracks_in_folder(&folder).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MirrorProgressPayload {
    pub track_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

#[tauri::command]
pub fn get_listening_stats(
    state: State<'_, AppState>,
    range: ListeningRange,
    tz_offset_secs: i32,
) -> Result<ListeningStatsReport, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_listening_stats(range, tz_offset_secs)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_sync_node_info(state: State<'_, AppState>) -> Result<SyncNodeInfo, String> {
    Ok(state.sync_service.node_info())
}

#[tauri::command]
pub fn regenerate_pairing_pin(state: State<'_, AppState>) -> Result<SyncNodeInfo, String> {
    Ok(state.sync_service.regenerate_pin())
}

#[tauri::command]
pub fn list_lan_peers(state: State<'_, AppState>) -> Result<Vec<LanPeer>, String> {
    state.sync_service.list_peers().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pair_lan_peer(
    state: State<'_, AppState>,
    address: String,
    port: u16,
    pin: String,
) -> Result<LanPeer, String> {
    // Run blocking HTTP client strictly on a plain OS thread outside Tokio.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let res = state
                .sync_service
                .pair_with(&address, port, &pin)
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    });
    rx.recv().map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn unpair_lan_peer(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<Vec<LanPeer>, String> {
    state
        .sync_service
        .unpair(&device_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_with_peer(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: String,
) -> Result<MergeSummary, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let res = state
                .sync_service
                .sync_with_peer(&device_id)
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    });
    let summary = rx.recv().map_err(|e| e.to_string())??;
    let _ = app.emit("plinth://stats-updated", true);
    Ok(summary)
}

#[tauri::command]
pub async fn browse_peer_catalog(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<Vec<RemoteTrackInfo>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let res = state
                .sync_service
                .browse_peer_catalog(&device_id)
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    });
    rx.recv().map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn mirror_remote_track(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: String,
    track_id: String,
) -> Result<TrackMeta, String> {
    let dest_dir = state.sync_download_dir.clone();
    let app_prog = app.clone();
    let tid_prog = track_id.clone();

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let res = state
                .sync_service
                .mirror_track(&device_id, &track_id, &dest_dir, move |downloaded, total| {
                    let _ = app_prog.emit(
                        "plinth://mirror-progress",
                        MirrorProgressPayload {
                            track_id: tid_prog.clone(),
                            downloaded_bytes: downloaded,
                            total_bytes: total,
                        },
                    );
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    });

    let saved_path = rx.recv().map_err(|e| e.to_string())??;
    let folder_str = dest_dir.to_string_lossy().to_string();
    let scanned = library_db::scan_folders(std::slice::from_ref(&folder_str), |_, _| {});
    let target_str = saved_path.to_string_lossy().to_string();

    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.add_folder(&folder_str).map_err(|e| e.to_string())?;
    db.upsert_scanned_entries(&scanned)
        .map_err(|e| e.to_string())?;

    let found = db
        .list_tracks()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|t| t.path == target_str)
        .ok_or_else(|| "mirrored track indexed under different path".to_string())?;
    Ok(found)
}

#[tauri::command]
pub async fn stream_remote_track(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: String,
    track_id: String,
) -> Result<PlaybackSnapshot, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let res = state
                .sync_service
                .open_remote_stream(&device_id, &track_id)
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    });

    let (info, source) = rx.recv().map_err(|e| e.to_string())??;
    state.play_remote_stream(&app, info, source)
}

#[tauri::command]
pub fn seed_demo_track(app: AppHandle, state: State<'_, AppState>) -> Result<TrackMeta, String> {
    let demo_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("demo-music");
    let wav_path = library_db::ensure_demo_track(&demo_dir).map_err(|e| e.to_string())?;
    let folder_str = demo_dir.to_string_lossy().to_string();
    let scanned = library_db::scan_folders(std::slice::from_ref(&folder_str), |_, _| {});
    let wav_str = wav_path.to_string_lossy().to_string();

    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.add_folder(&folder_str).map_err(|e| e.to_string())?;
    db.upsert_scanned_entries(&scanned)
        .map_err(|e| e.to_string())?;

    let demo = db
        .list_tracks()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|t| t.path == wav_str)
        .ok_or_else(|| "failed to index generated demo track".to_string())?;
    drop(db);

    if let Ok(mut q) = state.queue.lock() {
        if !q.items.contains(&demo.id) {
            q.add(demo.id.clone());
        }
    }
    if let Ok(qs) = state.queue_snapshot() {
        let _ = app.emit("plinth://queue", &qs);
    }
    Ok(demo)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported_tracks: Vec<TrackMeta>,
    pub imported_lyrics_count: usize,
    pub enriched_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportStatusPayload {
    pub phase: String,
    pub message: String,
    pub done: usize,
    pub total: usize,
}

#[tauri::command]
pub fn get_system_music_dir(app: AppHandle) -> Result<Option<String>, String> {
    Ok(app
        .path()
        .audio_dir()
        .ok()
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn search_online_metadata(query: String) -> Result<Vec<OnlineMetadataMatch>, String> {
    tauri::async_runtime::spawn_blocking(move || lookup_online_metadata(&query))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn enrich_track_metadata(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
    candidate: Option<OnlineMetadataMatch>,
) -> Result<TrackMeta, String> {
    let track = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_track(&track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("track not found: {track_id}"))?
    };

    let enriched: ScannedTrack = tauri::async_runtime::spawn_blocking(move || -> Result<ScannedTrack, String> {
        let scanned = parse_audio_file(Path::new(&track.path))
            .ok_or_else(|| format!("unable to read audio file: {}", track.path))?;
        let chosen = match candidate {
            Some(c) => c,
            None => {
                let query = clean_query_from_track(&scanned.meta.title, &scanned.meta.artist);
                let mut matches = lookup_online_metadata(&query).map_err(|e| e.to_string())?;
                if matches.is_empty() {
                    return Err(format!("No online metadata match found for \"{query}\""));
                }
                matches.remove(0)
            }
        };
        let enriched_track = enrich_scanned_track(&scanned, &chosen);
        let existing_lyrics = load_track_lyrics(Path::new(&enriched_track.meta.path));
        if existing_lyrics.synced.is_empty() && existing_lyrics.unsynced.is_none() {
            let _ = fetch_and_save_lyrics_for_meta(&enriched_track.meta);
        }
        Ok(enriched_track)
    })
    .await
    .map_err(|e| e.to_string())??;

    let updated = {
        let mut db = state.db.lock().map_err(|e| e.to_string())?;
        db.upsert_single_scanned_track(&enriched)
            .map_err(|e| e.to_string())?
    };

    let snap = state.engine.snapshot();
    if snap.track_id.as_deref() == Some(updated.id.as_str()) {
        state.sync_media_controls(&snap, Some(&updated));
    }
    if let Ok(qs) = state.queue_snapshot() {
        let _ = app.emit("plinth://queue", &qs);
    }
    Ok(updated)
}

#[tauri::command]
pub async fn import_local_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    auto_enrich: bool,
    active_track_id: Option<String>,
) -> Result<ImportResult, String> {
    let (active_folders, existing_tracks) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        (
            db.list_folders().map_err(|e| e.to_string())?,
            db.list_tracks().map_err(|e| e.to_string())?,
        )
    };
    let import_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("imported-music");

    let app_clone = app.clone();
    let import_dir_bg = import_dir.clone();
    let (
        scanned_items,
        registered_dirs,
        used_import_dir,
        imported_lyrics_count,
        skipped_count,
        enriched_count,
    ) = tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        let mut dirs_to_register: Vec<String> = Vec::new();
        let mut file_paths: Vec<PathBuf> = Vec::new();
        let mut lrc_paths: Vec<PathBuf> = Vec::new();
        let mut skipped = 0usize;

        for raw in paths {
            let p = PathBuf::from(&raw);
            if p.is_dir() {
                dirs_to_register.push(p.to_string_lossy().to_string());
            } else if p.is_file() {
                if is_supported_audio(&p) {
                    file_paths.push(p);
                } else if is_lyrics_file(&p) {
                    lrc_paths.push(p);
                } else {
                    skipped += 1;
                }
            } else {
                skipped += 1;
            }
        }

        let mut items: Vec<ScannedTrack> = Vec::new();
        let mut imported_lrc_targets: HashSet<PathBuf> = HashSet::new();
        if !dirs_to_register.is_empty() {
            let _ = app_clone.emit(
                "plinth://import-status",
                ImportStatusPayload {
                    phase: "scanning".into(),
                    message: "Scanning selected folders...".into(),
                    done: 0,
                    total: dirs_to_register.len(),
                },
            );
            items.extend(library_db::scan_folders(&dirs_to_register, |done, total| {
                let _ = app_clone.emit("plinth://scan-progress", ScanProgressPayload { done, total });
            }));
        }

        let mut copied_to_import_dir = false;
        let has_audio_or_dirs = !file_paths.is_empty() || !dirs_to_register.is_empty();
        if !file_paths.is_empty() {
            let total_files = file_paths.len();
            for (idx, src) in file_paths.iter().enumerate() {
                let _ = app_clone.emit(
                    "plinth://import-status",
                    ImportStatusPayload {
                        phase: "copying".into(),
                        message: format!(
                            "Importing {}",
                            src.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("audio file")
                        ),
                        done: idx + 1,
                        total: total_files,
                    },
                );
                let already_watched = active_folders
                    .iter()
                    .chain(dirs_to_register.iter())
                    .any(|f| src.starts_with(Path::new(f)));
                let target = if already_watched {
                    src.clone()
                } else {
                    fs::create_dir_all(&import_dir_bg).map_err(|e| e.to_string())?;
                    copied_to_import_dir = true;
                    let copied =
                        copy_unique_audio_file(src, &import_dir_bg).map_err(|e| e.to_string())?;
                    if copy_adjacent_sidecar_lrc(src, &copied) {
                        imported_lrc_targets.insert(copied.with_extension("lrc"));
                    }
                    copied
                };
                if let Some(parsed) = parse_audio_file(&target) {
                    items.push(parsed);
                } else {
                    skipped += 1;
                }
            }
        }

        if !lrc_paths.is_empty() {
            let total_lrc = lrc_paths.len();
            let allow_active_fallback = !has_audio_or_dirs && total_lrc == 1;
            for (idx, lrc_src) in lrc_paths.iter().enumerate() {
                let _ = app_clone.emit(
                    "plinth://import-status",
                    ImportStatusPayload {
                        phase: "lyrics".into(),
                        message: format!(
                            "Importing lyrics {}",
                            lrc_src
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("lyrics.lrc")
                        ),
                        done: idx + 1,
                        total: total_lrc,
                    },
                );
                let fallback_id = if allow_active_fallback {
                    active_track_id.as_deref()
                } else {
                    None
                };
                if let Some(audio_path) =
                    match_lyrics_target_audio(lrc_src, &items, &existing_tracks, fallback_id)
                {
                    if import_sidecar_lyrics(lrc_src, &audio_path).is_ok() {
                        imported_lrc_targets.insert(audio_path.with_extension("lrc"));
                    } else {
                        skipped += 1;
                    }
                } else {
                    skipped += 1;
                }
            }
        }

        let mut enriched = 0usize;
        if auto_enrich && !items.is_empty() {
            // ponytail: cap 25 per batch to avoid public API rate limits; move to background queue for bulk multi-album tagging
            let enrich_targets: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, s)| needs_online_enrichment(&s.meta))
                .map(|(idx, _)| idx)
                .take(25)
                .collect();
            let enrich_total = enrich_targets.len();
            for (step, item_idx) in enrich_targets.into_iter().enumerate() {
                let query = clean_query_from_track(
                    &items[item_idx].meta.title,
                    &items[item_idx].meta.artist,
                );
                let _ = app_clone.emit(
                    "plinth://import-status",
                    ImportStatusPayload {
                        phase: "enriching".into(),
                        message: format!("Fetching metadata online: {}", items[item_idx].meta.title),
                        done: step + 1,
                        total: enrich_total,
                    },
                );
                if let Ok(matches) = lookup_online_metadata(&query) {
                    if let Some(first) = matches.first() {
                        items[item_idx] = enrich_scanned_track(&items[item_idx], first);
                        enriched += 1;
                    }
                }
            }

            let lyrics_targets: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let artist = s.meta.artist.trim();
                    if artist.is_empty() || artist.eq_ignore_ascii_case("Unknown Artist") {
                        return false;
                    }
                    let existing = load_track_lyrics(Path::new(&s.meta.path));
                    existing.synced.is_empty() && existing.unsynced.is_none()
                })
                .map(|(idx, _)| idx)
                .take(25)
                .collect();
            let lyrics_total = lyrics_targets.len();
            for (step, item_idx) in lyrics_targets.into_iter().enumerate() {
                let _ = app_clone.emit(
                    "plinth://import-status",
                    ImportStatusPayload {
                        phase: "lyrics".into(),
                        message: format!("Fetching lyrics online: {}", items[item_idx].meta.title),
                        done: step + 1,
                        total: lyrics_total,
                    },
                );
                if let Ok(Some(_)) = fetch_and_save_lyrics_for_meta(&items[item_idx].meta) {
                    imported_lrc_targets.insert(Path::new(&items[item_idx].meta.path).with_extension("lrc"));
                }
            }
        }

        let imported_lyrics = imported_lrc_targets.len();

        Ok((
            items,
            dirs_to_register,
            copied_to_import_dir,
            imported_lyrics,
            skipped,
            enriched,
        ))
    })
    .await
    .map_err(|e| e.to_string())??;

    let imported_tracks = {
        let mut db = state.db.lock().map_err(|e| e.to_string())?;
        for dir in &registered_dirs {
            db.add_folder(dir).map_err(|e| e.to_string())?;
        }
        if used_import_dir {
            db.add_folder(&import_dir.to_string_lossy())
                .map_err(|e| e.to_string())?;
        }
        db.upsert_scanned_entries(&scanned_items)
            .map_err(|e| e.to_string())?
    };

    if !imported_tracks.is_empty() {
        if let Ok(mut q) = state.queue.lock() {
            for t in &imported_tracks {
                if !q.items.contains(&t.id) {
                    q.add(t.id.clone());
                }
            }
        }
        if let Ok(qs) = state.queue_snapshot() {
            let _ = app.emit("plinth://queue", &qs);
        }
    }

    Ok(ImportResult {
        imported_tracks,
        imported_lyrics_count,
        enriched_count,
        skipped_count,
    })
}

fn copy_adjacent_sidecar_lrc(src_audio: &Path, target_audio: &Path) -> bool {
    let Some(sidecar) = find_sidecar_lrc(src_audio) else {
        return false;
    };
    import_sidecar_lyrics(&sidecar, target_audio).is_ok()
}

fn normalized_stem(path: &Path) -> Option<String> {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
}

fn match_lyrics_target_audio(
    lrc_path: &Path,
    imported_items: &[ScannedTrack],
    existing_tracks: &[TrackMeta],
    fallback_active_track_id: Option<&str>,
) -> Option<PathBuf> {
    let lrc_stem = normalized_stem(lrc_path)?;

    if let Some(item) = imported_items
        .iter()
        .find(|s| normalized_stem(Path::new(&s.meta.path)).as_deref() == Some(lrc_stem.as_str()))
    {
        return Some(PathBuf::from(&item.meta.path));
    }

    if let Some(track) = existing_tracks
        .iter()
        .find(|t| normalized_stem(Path::new(&t.path)).as_deref() == Some(lrc_stem.as_str()))
    {
        return Some(PathBuf::from(&track.path));
    }

    if let Some(track) = existing_tracks
        .iter()
        .find(|t| t.title.trim().eq_ignore_ascii_case(&lrc_stem))
    {
        return Some(PathBuf::from(&track.path));
    }

    if let Some(active_id) = fallback_active_track_id {
        if let Some(track) = existing_tracks.iter().find(|t| t.id == active_id) {
            return Some(PathBuf::from(&track.path));
        }
    }

    None
}

fn copy_unique_audio_file(src: &Path, dest_dir: &Path) -> std::io::Result<PathBuf> {
    let file_name = src
        .file_name()
        .ok_or_else(|| std::io::Error::other("missing source file name"))?;
    let direct = dest_dir.join(file_name);
    let src_len = fs::metadata(src)?.len();

    if direct.exists() {
        if fs::metadata(&direct).map(|m| m.len()).ok() == Some(src_len) {
            return Ok(direct);
        }
        let stem = src
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("track");
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        for suffix in 2..=999 {
            let candidate = dest_dir.join(format!("{stem}-{suffix}{ext}"));
            if !candidate.exists() {
                fs::copy(src, &candidate)?;
                return Ok(candidate);
            }
        }
        return Err(std::io::Error::other("too many files with the same name in the import folder"));
    }

    fs::copy(src, &direct)?;
    Ok(direct)
}

#[tauri::command]
pub fn play_track_list(
    app: AppHandle,
    state: State<'_, AppState>,
    track_ids: Vec<String>,
    start_index: Option<usize>,
    shuffle: Option<bool>,
) -> Result<PlaybackSnapshot, String> {
    if track_ids.is_empty() {
        return Ok(state.engine.snapshot());
    }
    let idx = if let Some(i) = start_index {
        i.min(track_ids.len() - 1)
    } else if shuffle == Some(true) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        nanos % track_ids.len()
    } else {
        0
    };
    let chosen_id = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_tracks(track_ids, idx);
        if let Some(sh) = shuffle {
            q.shuffle = sh;
        }
        q.current_id().map(str::to_string)
    };
    let snap = if let Some(id) = chosen_id {
        state.play_track_id(&app, &id)?
    } else {
        state.engine.snapshot()
    };
    if let Ok(qs) = state.queue_snapshot() {
        let _ = app.emit("plinth://queue", &qs);
    }
    Ok(snap)
}

#[tauri::command]
pub fn queue_clear(app: AppHandle, state: State<'_, AppState>) -> Result<QueueSnapshot, String> {
    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.clear_upcoming();
    }
    state.sync_preload_next();
    let qs = state.queue_snapshot()?;
    let _ = app.emit("plinth://queue", &qs);
    Ok(qs)
}

#[tauri::command]
pub fn get_liked_track_ids(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_liked_track_ids().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_track_liked(state: State<'_, AppState>, track_id: String) -> Result<bool, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.toggle_track_liked(&track_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_recently_played(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<TrackMeta>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_recently_played_tracks(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_album_tracks(
    state: State<'_, AppState>,
    album: String,
    artist: String,
) -> Result<Vec<TrackMeta>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_tracks_for_album(&album, &artist)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_artist_tracks(
    state: State<'_, AppState>,
    artist: String,
) -> Result<Vec<TrackMeta>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_tracks_for_artist(&artist)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_track_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.add_track_to_playlist(&playlist_id, &track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_track_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.remove_track_from_playlist(&playlist_id, &track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rename_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    name: String,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.rename_playlist(&playlist_id, &name)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_meta(id: &str, path: &str, title: &str) -> TrackMeta {
        TrackMeta {
            id: id.into(),
            path: path.into(),
            folder: ".".into(),
            title: title.into(),
            artist: "Artist".into(),
            album: "Album".into(),
            album_artist: None,
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            composer: None,
            duration_ms: 10_000,
            codec: "WAV".into(),
            sample_rate_hz: 44_100,
            bit_depth: Some(16),
            bitrate_kbps: 1411,
            lossless: true,
            bpm: None,
            replay_gain_track_db: None,
            replay_gain_album_db: None,
            cover_hash: None,
            sleeve_tint: None,
            added_at_unix: 0,
        }
    }

    #[test]
    fn copies_sidecar_lrc_including_collision_rename() {
        let base = std::env::temp_dir().join("plinth_cmd_sidecar_test");
        let _ = fs::remove_dir_all(&base);
        let src_dir = base.join("src");
        let dest_dir = base.join("dest");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dest_dir).unwrap();

        let src_audio = src_dir.join("song.wav");
        let src_lrc = src_dir.join("song.lrc");
        fs::write(&src_audio, b"different-length-audio").unwrap();
        fs::write(&src_lrc, "[00:01.00]Hello from sidecar\n").unwrap();

        // Pre-populate dest with a same-named file of different length to force -2 rename.
        fs::write(dest_dir.join("song.wav"), b"old").unwrap();

        let copied = copy_unique_audio_file(&src_audio, &dest_dir).expect("copy unique");
        assert_eq!(copied.file_name().unwrap().to_string_lossy(), "song-2.wav");
        assert!(copy_adjacent_sidecar_lrc(&src_audio, &copied));

        let loaded = load_track_lyrics(&copied);
        assert_eq!(loaded.source, "sidecar.lrc");
        assert_eq!(loaded.synced.len(), 1);
        assert_eq!(loaded.synced[0].text, "Hello from sidecar");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn matches_standalone_lrc_by_stem_then_title_then_active_fallback() {
        let existing = vec![
            sample_meta("t1", "/music/01 - Alpha.flac", "Alpha Song"),
            sample_meta("t2", "/music/02 - Beta.flac", "Beta Song"),
        ];

        let by_stem = match_lyrics_target_audio(
            Path::new("/downloads/01 - alpha.lrc"),
            &[],
            &existing,
            Some("t2"),
        );
        assert_eq!(by_stem, Some(PathBuf::from("/music/01 - Alpha.flac")));

        let by_title = match_lyrics_target_audio(
            Path::new("/downloads/beta song.lrc"),
            &[],
            &existing,
            Some("t1"),
        );
        assert_eq!(by_title, Some(PathBuf::from("/music/02 - Beta.flac")));

        let by_fallback = match_lyrics_target_audio(
            Path::new("/downloads/random.lrc"),
            &[],
            &existing,
            Some("t2"),
        );
        assert_eq!(by_fallback, Some(PathBuf::from("/music/02 - Beta.flac")));

        let unmatched = match_lyrics_target_audio(
            Path::new("/downloads/random.lrc"),
            &[],
            &existing,
            None,
        );
        assert_eq!(unmatched, None);
    }
}
