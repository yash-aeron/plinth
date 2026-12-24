mod commands;
mod media_controls;
mod state;

use audio_core::{AudioEngine, EngineEvent, PlaybackStatus};
use lan_sync::LanSyncService;
use library_db::LibraryDb;
use media_controls::MediaControlsManager;
use state::{AppState, QueueManager, SleepTimerState};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data = app.path().app_data_dir()?;
            let db_path = app_data.join("plinth.sqlite");
            let sync_download_dir = app_data.join("synced-music");
            let mut db = LibraryDb::open(&db_path)?;
            let _ = db.ensure_default_smart_playlists();
            let identity = db.get_or_init_device_identity()?;
            let mut tracks = db.list_tracks().unwrap_or_default();
            if tracks.is_empty() {
                let demo_dir = app_data.join("demo-music");
                if library_db::ensure_demo_track(&demo_dir).is_ok() {
                    let folder_str = demo_dir.to_string_lossy().to_string();
                    let _ = db.add_folder(&folder_str);
                    let scanned =
                        library_db::scan_folders(std::slice::from_ref(&folder_str), |_, _| {});
                    let active = db.list_folders().unwrap_or_default();
                    let _ = db.upsert_scanned_batch(&scanned, &active);
                    tracks = db.list_tracks().unwrap_or_default();
                }
            }
            let initial_ids: Vec<String> = tracks.into_iter().map(|t| t.id).collect();
            let initial_index = if initial_ids.is_empty() { None } else { Some(0) };

            let db_arc = Arc::new(Mutex::new(db));
            let sync_service = LanSyncService::start(Arc::clone(&db_arc), "0.0.0.0:48910")
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            let engine = AudioEngine::new()?;
            let media = MediaControlsManager::init(app.handle());

            app.manage(AppState {
                db: db_arc,
                engine,
                queue: Mutex::new(QueueManager {
                    items: initial_ids,
                    current_index: initial_index,
                    ..Default::default()
                }),
                media: Mutex::new(media),
                sleep_timer: Mutex::new(SleepTimerState::Off),
                sync_service,
                sync_download_dir,
                device_id: identity.device_id,
                play_tracker: Mutex::new(None),
            });

            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("plinth-telemetry".into())
                .spawn(move || {
                    let mut tick: u64 = 0;
                    let mut was_playing = false;
                    loop {
                        std::thread::sleep(Duration::from_millis(40));
                        let Some(st) = handle.try_state::<AppState>() else {
                            break;
                        };

                        for ev in st.engine.drain_events() {
                            match ev {
                                EngineEvent::TrackTransitioned { track_id } => {
                                    st.handle_track_transition(&handle, &track_id);
                                }
                                EngineEvent::TrackEnded => {
                                    st.handle_track_ended(&handle);
                                }
                                EngineEvent::Error(msg) => {
                                    let _ = handle.emit("plinth://audio-error", msg);
                                }
                            }
                        }

                        if tick % 25 == 0 {
                            st.poll_sleep_timer(&handle);
                        }

                        let snap = st.engine.snapshot();
                        let playing = snap.status == PlaybackStatus::Playing;
                        st.tick_play_tracker(playing);

                        if playing || was_playing {
                            let vu = st.engine.vu_levels();
                            let _ = handle.emit("plinth://vu", &vu);
                            if tick % 3 == 0 || playing != was_playing {
                                let _ = handle.emit("plinth://playback", &snap);
                            }
                            was_playing =
                                playing || vu.left_peak_db > -59.0 || vu.right_peak_db > -59.0;
                        }
                        tick = tick.wrapping_add(1);
                    }
                })?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_status,
            commands::add_music_folder,
            commands::remove_music_folder,
            commands::list_music_folders,
            commands::scan_library,
            commands::get_tracks,
            commands::search_tracks,
            commands::get_albums,
            commands::get_artists,
            commands::get_folder_summaries,
            commands::get_cover_data_url,
            commands::get_waveform,
            commands::play_track,
            commands::toggle_play,
            commands::seek_ms,
            commands::next_track,
            commands::prev_track,
            commands::set_volume_db,
            commands::set_muted,
            commands::set_speed,
            commands::set_speed_pitch_mode,
            commands::set_shuffle,
            commands::set_repeat_mode,
            commands::get_playback_state,
            commands::get_queue,
            commands::queue_play_next,
            commands::queue_add,
            commands::queue_reorder,
            commands::queue_remove,
            commands::get_eq_config,
            commands::set_eq_config,
            commands::list_eq_presets,
            commands::save_eq_preset,
            commands::delete_eq_preset,
            commands::set_replay_gain_mode,
            commands::set_crossfade_ms,
            commands::set_pitch_semitones,
            commands::set_sleep_timer,
            commands::get_sleep_timer,
            commands::get_track_lyrics,
            commands::import_track_lyrics,
            commands::fetch_track_lyrics_online,
            commands::update_track_tags,
            commands::list_playlists,
            commands::get_playlist_tracks,
            commands::create_static_playlist,
            commands::save_queue_as_playlist,
            commands::create_smart_playlist,
            commands::delete_playlist,
            commands::get_tracks_in_folder,
            commands::get_listening_stats,
            commands::get_sync_node_info,
            commands::regenerate_pairing_pin,
            commands::list_lan_peers,
            commands::pair_lan_peer,
            commands::unpair_lan_peer,
            commands::sync_with_peer,
            commands::browse_peer_catalog,
            commands::mirror_remote_track,
            commands::stream_remote_track,
            commands::seed_demo_track,
            commands::get_system_music_dir,
            commands::search_online_metadata,
            commands::enrich_track_metadata,
            commands::import_local_paths,
            commands::play_track_list,
            commands::queue_clear,
            commands::get_liked_track_ids,
            commands::toggle_track_liked,
            commands::get_recently_played,
            commands::get_album_tracks,
            commands::get_artist_tracks,
            commands::add_track_to_playlist,
            commands::remove_track_from_playlist,
            commands::rename_playlist,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Plinth");
}
