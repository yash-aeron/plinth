use audio_core::PlaybackStatus;
use tauri::{AppHandle, Emitter, Manager};

#[cfg(target_os = "windows")]
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
#[cfg(target_os = "windows")]
use std::time::Duration;

enum MediaAction {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Prev,
    SeekMs(u64),
}

#[derive(Default)]
pub struct MediaControlsManager {
    #[cfg(target_os = "windows")]
    inner: Option<MediaControls>,
    last_cover_hash: Option<String>,
    #[cfg(target_os = "android")]
    title: String,
    #[cfg(target_os = "android")]
    artist: String,
    #[cfg(target_os = "android")]
    album: String,
    #[cfg(target_os = "android")]
    duration_ms: u64,
    #[cfg(target_os = "android")]
    pending_cover_action: i32,
    #[cfg(target_os = "android")]
    pending_cover_bytes: Option<Vec<u8>>,
}

impl MediaControlsManager {
    pub fn init(app: &AppHandle) -> Self {
        #[cfg(target_os = "android")]
        let _ = android_bridge::APP_HANDLE.set(app.clone());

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
                        let mapped = match event {
                            MediaControlEvent::Play => MediaAction::Play,
                            MediaControlEvent::Pause => MediaAction::Pause,
                            MediaControlEvent::Toggle => MediaAction::Toggle,
                            MediaControlEvent::Stop => MediaAction::Stop,
                            MediaControlEvent::Next => MediaAction::Next,
                            MediaControlEvent::Previous => MediaAction::Prev,
                            MediaControlEvent::SetPosition(pos) => {
                                MediaAction::SeekMs(pos.0.as_millis() as u64)
                            }
                            _ => return,
                        };
                        dispatch_media_action(&app_handle, mapped);
                    }) {
                        eprintln!("plinth: failed to attach SMTC callback: {err:?}");
                    }
                    return Self {
                        inner: Some(controls),
                        ..Default::default()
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

    /// Returns true if the active track's cover hash differs from the last pushed artwork.
    pub fn needs_cover_push(&self, next_hash: Option<&str>) -> bool {
        self.last_cover_hash.as_deref() != next_hash
    }

    pub fn set_metadata(&mut self, title: &str, artist: &str, album: &str, duration_ms: u64) {
        self.set_metadata_with_cover(title, artist, album, duration_ms, None, None);
    }

    pub fn set_metadata_with_cover(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        duration_ms: u64,
        cover_hash: Option<&str>,
        cover_bytes: Option<Vec<u8>>,
    ) {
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

        #[cfg(target_os = "android")]
        {
            self.title = title.to_string();
            self.artist = artist.to_string();
            self.album = album.to_string();
            self.duration_ms = duration_ms;
            if let Some(bytes) = cover_bytes {
                self.pending_cover_action = 1;
                self.pending_cover_bytes = Some(bytes);
                self.last_cover_hash = cover_hash.map(str::to_string);
            } else if self.last_cover_hash.as_deref() != cover_hash {
                self.pending_cover_action = 0;
                self.pending_cover_bytes = None;
                self.last_cover_hash = cover_hash.map(str::to_string);
            }
        }

        #[cfg(not(target_os = "android"))]
        {
            let _ = cover_bytes;
            if self.last_cover_hash.as_deref() != cover_hash {
                self.last_cover_hash = cover_hash.map(str::to_string);
            }
        }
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

        #[cfg(target_os = "android")]
        {
            let status_code = match status {
                PlaybackStatus::Stopped => 0,
                PlaybackStatus::Playing => 1,
                PlaybackStatus::Paused => 2,
            };
            let cover_action = self.pending_cover_action;
            let cover_bytes = self.pending_cover_bytes.take();
            self.pending_cover_action = -1;

            android_bridge::push_playback_update(
                &self.title,
                &self.artist,
                &self.album,
                self.duration_ms,
                position_ms,
                status_code,
                cover_action,
                cover_bytes.as_deref(),
            );
        }

        #[cfg(not(any(target_os = "windows", target_os = "android")))]
        let _ = (status, position_ms);
    }
}

fn dispatch_media_action(app: &AppHandle, action: MediaAction) {
    use crate::state::AppState;

    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    match action {
        MediaAction::Play => state.engine.play(),
        MediaAction::Pause => state.engine.pause(),
        MediaAction::Toggle => {
            if state.engine.snapshot().track_id.is_none() {
                let first = state
                    .queue
                    .lock()
                    .ok()
                    .and_then(|q| q.current_id().map(str::to_string));
                if let Some(id) = first {
                    let _ = state.play_track_id(app, &id);
                }
                return;
            }
            state.engine.toggle_play();
        }
        MediaAction::Stop => state.engine.stop(),
        MediaAction::Next => {
            let next_id = state.queue.lock().ok().and_then(|mut q| q.advance_next());
            if let Some(id) = next_id {
                let _ = state.play_track_id(app, &id);
                if let Ok(qs) = state.queue_snapshot() {
                    let _ = app.emit("plinth://queue", &qs);
                }
            }
            return;
        }
        MediaAction::Prev => {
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
        MediaAction::SeekMs(pos) => state.engine.seek_ms(pos),
    }

    let snap = state.engine.snapshot();
    state.sync_media_controls(&snap, None);
    let _ = app.emit("plinth://playback", &snap);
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

#[cfg(target_os = "android")]
mod android_bridge {
    use super::{dispatch_media_action, MediaAction};
    use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
    use jni::sys::jlong;
    use jni::{JNIEnv, JavaVM};
    use std::sync::OnceLock;
    use tauri::AppHandle;

    pub static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();
    static SERVICE_CLASS: OnceLock<GlobalRef> = OnceLock::new();

    fn get_vm_and_context() -> Option<(JavaVM, JObject<'static>)> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let context = unsafe { JObject::from_raw(ctx.context().cast()) };
        Some((vm, context))
    }

    fn resolve_service_class<'a>(
        env: &mut JNIEnv<'a>,
        context: &JObject<'_>,
    ) -> Option<JClass<'a>> {
        if let Some(global) = SERVICE_CLASS.get() {
            if let Ok(local) = env.new_local_ref(global.as_obj()) {
                return Some(JClass::from(local));
            }
        }

        let loader = env
            .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
            .ok()?
            .l()
            .ok()?;
        let class_name = env.new_string("com.plinth.music.PlinthMediaService").ok()?;
        let loaded = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&class_name)],
            )
            .ok()?
            .l()
            .ok()?;
        if let Ok(global) = env.new_global_ref(&loaded) {
            let _ = SERVICE_CLASS.set(global);
        }
        Some(JClass::from(loaded))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_playback_update(
        title: &str,
        artist: &str,
        album: &str,
        duration_ms: u64,
        position_ms: u64,
        status_code: i32,
        cover_action: i32,
        cover_bytes: Option<&[u8]>,
    ) {
        let Some((vm, context)) = get_vm_and_context() else {
            return;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return;
        };
        let Some(cls) = resolve_service_class(&mut env, &context) else {
            let _ = env.exception_clear();
            return;
        };

        let Ok(j_title) = env.new_string(title) else { return };
        let Ok(j_artist) = env.new_string(artist) else { return };
        let Ok(j_album) = env.new_string(album) else { return };
        let j_cover: JObject = match cover_bytes {
            Some(bytes) => match env.byte_array_from_slice(bytes) {
                Ok(arr) => arr.into(),
                Err(_) => JObject::null(),
            },
            None => JObject::null(),
        };

        let res = env.call_static_method(
            cls,
            "updatePlaybackFromNative",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JJII[B)V",
            &[
                JValue::Object(&context),
                JValue::Object(&j_title),
                JValue::Object(&j_artist),
                JValue::Object(&j_album),
                JValue::Long(duration_ms.min(i64::MAX as u64) as i64),
                JValue::Long(position_ms.min(i64::MAX as u64) as i64),
                JValue::Int(status_code),
                JValue::Int(cover_action),
                JValue::Object(&j_cover),
            ],
        );
        if res.is_err() {
            let _ = env.exception_clear();
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_com_plinth_music_PlinthMediaService_nativeOnMediaAction(
        mut env: JNIEnv,
        _this: JObject,
        action: JString,
        seek_ms: jlong,
    ) {
        let Ok(action_jstr) = env.get_string(&action) else {
            return;
        };
        let action_str = action_jstr.to_string_lossy().to_string();
        let Some(app) = APP_HANDLE.get().cloned() else {
            return;
        };
        let mapped = match action_str.as_str() {
            "PLAY" => MediaAction::Play,
            "PAUSE" => MediaAction::Pause,
            "TOGGLE" => MediaAction::Toggle,
            "STOP" => MediaAction::Stop,
            "NEXT" => MediaAction::Next,
            "PREV" => MediaAction::Prev,
            "SEEK" => MediaAction::SeekMs(seek_ms.max(0) as u64),
            _ => return,
        };
        std::thread::spawn(move || dispatch_media_action(&app, mapped));
    }
}
