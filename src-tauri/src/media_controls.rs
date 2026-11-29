use audio_core::PlaybackStatus;
use tauri::AppHandle;

#[cfg(target_os = "windows")]
use tauri::Manager;

#[cfg(target_os = "windows")]
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
#[cfg(target_os = "windows")]
use std::time::Duration;

#[derive(Default)]
pub struct MediaControlsManager {
    #[cfg(target_os = "windows")]
    inner: Option<MediaControls>,
}

impl MediaControlsManager {
    pub fn init(app: &AppHandle) -> Self {
        #[cfg(target_os = "windows")]
        {
            let hwnd = get_windows_hwnd(app, "main");
            let config = PlatformConfig {
                dbus_name: "plinth",
                display_name: "Plinth",
                hwnd,
            };
            match MediaControls::new(config) {
                Ok(mut controls) => {
                    let app_handle = app.clone();
                    if let Err(err) = controls.attach(move |event: MediaControlEvent| {
                        handle_smtc_event(&app_handle, event);
                    }) {
                        eprintln!("plinth: failed to attach SMTC callback: {err:?}");
                    }
                    return Self {
                        inner: Some(controls),
                    };
                }
                Err(err) => {
                    eprintln!("plinth: SMTC unavailable: {err:?}");
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        let _ = app;

        Self::default()
    }

    pub fn set_metadata(&mut self, title: &str, artist: &str, album: &str, duration_ms: u64) {
        #[cfg(target_os = "windows")]
        if let Some(ref mut controls) = self.inner {
            let _ = controls.set_metadata(MediaMetadata {
                title: Some(title),
                artist: Some(artist),
                album: Some(album),
                duration: if duration_ms > 0 {
                    Some(Duration::from_millis(duration_ms))
                } else {
                    None
                },
                ..Default::default()
            });
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (title, artist, album, duration_ms);
    }

    pub fn set_playback(&mut self, status: PlaybackStatus, position_ms: u64) {
        #[cfg(target_os = "windows")]
        if let Some(ref mut controls) = self.inner {
            let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
            let state = match status {
                PlaybackStatus::Playing => MediaPlayback::Playing { progress },
                PlaybackStatus::Paused => MediaPlayback::Paused { progress },
                PlaybackStatus::Stopped => MediaPlayback::Stopped,
            };
            let _ = controls.set_playback(state);
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (status, position_ms);
    }
}

#[cfg(target_os = "windows")]
fn get_windows_hwnd(app: &AppHandle, label: &str) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let window = app.get_webview_window(label)?;
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn handle_smtc_event(app: &AppHandle, event: MediaControlEvent) {
    use crate::state::AppState;
    use tauri::Emitter;

    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    match event {
        MediaControlEvent::Play => {
            state.engine.play();
        }
        MediaControlEvent::Pause => {
            state.engine.pause();
        }
        MediaControlEvent::Toggle => {
            state.engine.toggle_play();
        }
        MediaControlEvent::Stop => {
            state.engine.stop();
        }
        MediaControlEvent::Next => {
            let next_id = state.queue.lock().ok().and_then(|mut q| q.advance_next());
            if let Some(id) = next_id {
                let _ = state.play_track_id(app, &id);
                if let Ok(qs) = state.queue_snapshot() {
                    let _ = app.emit("plinth://queue", &qs);
                }
            }
            return;
        }
        MediaControlEvent::Previous => {
            let snap = state.engine.snapshot();
            if snap.position_ms > 4000 {
                state.engine.seek_ms(0);
            } else {
                let prev_id = state.queue.lock().ok().and_then(|mut q| q.step_prev());
                if let Some(id) = prev_id {
                    let _ = state.play_track_id(app, &id);
                    if let Ok(qs) = state.queue_snapshot() {
                        let _ = app.emit("plinth://queue", &qs);
                    }
                }
                return;
            }
        }
        MediaControlEvent::SetPosition(pos) => {
            state.engine.seek_ms(pos.0.as_millis() as u64);
        }
        _ => {}
    }

    let snap = state.engine.snapshot();
    state.sync_media_controls(&snap, None);
    let _ = app.emit("plinth://playback", &snap);
}
