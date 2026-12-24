use audio_core::{AudioEngine, NextTrackSpec, PlaybackSnapshot, PlaybackStatus};
use lan_sync::{LanSyncService, RemoteTrackInfo};
use library_db::{LibraryDb, PlaySession, TrackMeta};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

use crate::media_controls::MediaControlsManager;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub tracks: Vec<TrackMeta>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
}

#[derive(Default)]
pub struct QueueManager {
    pub items: Vec<String>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
    pub pending_shuffle_next: Option<usize>,
}

impl QueueManager {
    pub fn set_from_library(&mut self, all_ids: Vec<String>, start_id: &str) {
        self.pending_shuffle_next = None;
        if let Some(pos) = all_ids.iter().position(|id| id == start_id) {
            self.items = all_ids;
            self.current_index = Some(pos);
        } else {
            self.items = vec![start_id.to_string()];
            self.current_index = Some(0);
        }
    }

    pub fn current_id(&self) -> Option<&str> {
        self.current_index
            .and_then(|idx| self.items.get(idx))
            .map(String::as_str)
    }

    pub fn peek_next_index(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        let cur = self.current_index?;
        match self.repeat_mode {
            RepeatMode::One => Some(cur),
            RepeatMode::All | RepeatMode::Off => {
                if self.shuffle && self.items.len() > 1 {
                    if let Some(idx) = self.pending_shuffle_next {
                        if idx < self.items.len() && idx != cur {
                            return Some(idx);
                        }
                    }
                    let nanos = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.subsec_nanos() as usize)
                        .unwrap_or(1);
                    let mut next = nanos % self.items.len();
                    if next == cur {
                        next = (cur + 1) % self.items.len();
                    }
                    self.pending_shuffle_next = Some(next);
                    Some(next)
                } else if cur + 1 < self.items.len() {
                    Some(cur + 1)
                } else if self.repeat_mode == RepeatMode::All {
                    Some(0)
                } else {
                    None
                }
            }
        }
    }

    pub fn peek_next_id(&mut self) -> Option<String> {
        let idx = self.peek_next_index()?;
        self.items.get(idx).cloned()
    }

    pub fn advance_next(&mut self) -> Option<String> {
        if self.items.is_empty() {
            return None;
        }
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
        let next_idx = self.peek_next_index()?;
        self.pending_shuffle_next = None;
        self.current_index = Some(next_idx);
        self.items.get(next_idx).cloned()
    }

    pub fn step_prev(&mut self) -> Option<String> {
        if self.items.is_empty() {
            return None;
        }
        self.pending_shuffle_next = None;
        let cur = self.current_index.unwrap_or(0);
        let prev = if cur > 0 {
            cur - 1
        } else {
            self.items.len() - 1
        };
        self.current_index = Some(prev);
        self.items.get(prev).cloned()
    }

    pub fn play_next(&mut self, track_id: String) {
        self.pending_shuffle_next = None;
        if let Some(cur) = self.current_index {
            let insert_at = (cur + 1).min(self.items.len());
            self.items.insert(insert_at, track_id);
        } else {
            self.items.push(track_id);
            self.current_index = Some(0);
        }
    }

    pub fn add(&mut self, track_id: String) {
        self.items.push(track_id);
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return;
        }
        self.pending_shuffle_next = None;
        let item = self.items.remove(from);
        self.items.insert(to, item);
        if let Some(cur) = self.current_index {
            self.current_index = Some(if cur == from {
                to
            } else if from < cur && to >= cur {
                cur - 1
            } else if from > cur && to <= cur {
                cur + 1
            } else {
                cur
            });
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        self.pending_shuffle_next = None;
        self.items.remove(index);
        if self.items.is_empty() {
            self.current_index = None;
            return;
        }
        if let Some(cur) = self.current_index {
            if index < cur {
                self.current_index = Some(cur - 1);
            } else if index == cur {
                self.current_index = Some(cur.min(self.items.len() - 1));
            }
        }
    }

    pub fn set_tracks(&mut self, ids: Vec<String>, start_index: usize) {
        self.pending_shuffle_next = None;
        self.current_index = if ids.is_empty() {
            None
        } else {
            Some(start_index.min(ids.len() - 1))
        };
        self.items = ids;
    }

    pub fn clear_upcoming(&mut self) {
        self.pending_shuffle_next = None;
        if let Some(cur_id) = self.current_id().map(str::to_string) {
            self.items = vec![cur_id];
            self.current_index = Some(0);
        } else {
            self.items.clear();
            self.current_index = None;
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "mode", content = "minutes", rename_all = "snake_case")]
pub enum SleepTimerSpec {
    Off,
    Minutes(u32),
    EndOfTrack,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepTimerStatus {
    pub mode: String,
    pub remaining_sec: Option<u64>,
}

#[derive(Default)]
pub enum SleepTimerState {
    #[default]
    Off,
    Until(Instant),
    EndOfTrack,
}

impl SleepTimerState {
    pub fn to_status(&self) -> SleepTimerStatus {
        match self {
            Self::Off => SleepTimerStatus {
                mode: "off".into(),
                remaining_sec: None,
            },
            Self::EndOfTrack => SleepTimerStatus {
                mode: "end_of_track".into(),
                remaining_sec: None,
            },
            Self::Until(deadline) => {
                let rem = deadline.saturating_duration_since(Instant::now()).as_secs();
                SleepTimerStatus {
                    mode: "minutes".into(),
                    remaining_sec: Some(rem),
                }
            }
        }
    }

    pub fn from_spec(spec: SleepTimerSpec) -> Self {
        match spec {
            SleepTimerSpec::Off => Self::Off,
            SleepTimerSpec::EndOfTrack => Self::EndOfTrack,
            SleepTimerSpec::Minutes(m) => {
                if m == 0 {
                    Self::EndOfTrack
                } else {
                    Self::Until(Instant::now() + Duration::from_secs(m as u64 * 60))
                }
            }
        }
    }
}

pub struct ActivePlayTracker {
    pub track_id: String,
    pub started_at_unix: i64,
    pub duration_ms: u64,
    pub accumulated_ms: u64,
    pub last_tick: Instant,
    pub is_local: bool,
}

pub struct AppState {
    pub db: Arc<Mutex<LibraryDb>>,
    pub engine: AudioEngine,
    pub queue: Mutex<QueueManager>,
    pub media: Mutex<MediaControlsManager>,
    pub sleep_timer: Mutex<SleepTimerState>,
    pub sync_service: LanSyncService,
    pub sync_download_dir: PathBuf,
    pub device_id: String,
    pub play_tracker: Mutex<Option<ActivePlayTracker>>,
}

impl AppState {
    pub fn play_track_id(
        &self,
        app: &AppHandle,
        track_id: &str,
    ) -> Result<PlaybackSnapshot, String> {
        self.flush_play_tracker(app, false);

        let track = {
            let db = self.db.lock().map_err(|e| e.to_string())?;
            db.get_track(track_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("track not found: {track_id}"))?
        };

        self.engine
            .load_and_play(
                track.id.clone(),
                PathBuf::from(&track.path),
                track.duration_ms,
                track.replay_gain_track_db,
                track.replay_gain_album_db,
            )
            .map_err(|e| e.to_string())?;

        self.start_play_tracker(&track.id, track.duration_ms, true);
        self.sync_preload_next();
        let snap = self.engine.snapshot();
        self.sync_media_controls(&snap, Some(&track));
        let _ = app.emit("plinth://playback", &snap);
        Ok(snap)
    }

    pub fn play_remote_stream(
        &self,
        app: &AppHandle,
        info: RemoteTrackInfo,
        source: lan_sync::HttpRangeMediaSource,
    ) -> Result<PlaybackSnapshot, String> {
        self.flush_play_tracker(app, false);

        let ext = PathBuf::from(&info.file_name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase());

        self.engine
            .load_and_play_source(
                format!("remote::{}", info.id),
                Box::new(source),
                ext,
                info.duration_ms,
                info.replay_gain_track_db,
                info.replay_gain_album_db,
            )
            .map_err(|e| e.to_string())?;

        self.engine.preload_next(None);
        self.start_play_tracker(&info.id, info.duration_ms, false);

        let snap = self.engine.snapshot();
        if let Ok(mut media) = self.media.lock() {
            media.set_metadata(&info.title, &info.artist, &info.album, info.duration_ms);
            media.set_playback(snap.status, snap.position_ms);
        }
        let _ = app.emit("plinth://remote-track", &info);
        let _ = app.emit("plinth://playback", &snap);
        Ok(snap)
    }

    fn start_play_tracker(&self, track_id: &str, duration_ms: u64, is_local: bool) {
        if let Ok(mut guard) = self.play_tracker.lock() {
            *guard = Some(ActivePlayTracker {
                track_id: track_id.to_string(),
                started_at_unix: unix_now(),
                duration_ms,
                accumulated_ms: 0,
                last_tick: Instant::now(),
                is_local,
            });
        }
    }

    pub fn tick_play_tracker(&self, is_playing: bool) {
        if let Ok(mut guard) = self.play_tracker.lock() {
            if let Some(ref mut tr) = *guard {
                let now = Instant::now();
                if is_playing {
                    tr.accumulated_ms = tr
                        .accumulated_ms
                        .saturating_add(now.saturating_duration_since(tr.last_tick).as_millis() as u64);
                }
                tr.last_tick = now;
            }
        }
    }

    pub fn flush_play_tracker(&self, app: &AppHandle, ended_naturally: bool) {
        let tracker_opt = self.play_tracker.lock().ok().and_then(|mut g| g.take());
        let Some(tr) = tracker_opt else {
            return;
        };
        if !tr.is_local || tr.accumulated_ms < 5_000 {
            return;
        }

        let completion_ratio = if tr.duration_ms > 0 {
            (tr.accumulated_ms as f32 / tr.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let skipped = !ended_naturally && completion_ratio < 0.5;
        let session_id = format!("sess-{}-{}", tr.track_id, tr.started_at_unix);
        let session = PlaySession {
            id: session_id,
            track_id: tr.track_id,
            device_id: self.device_id.clone(),
            started_at_unix: tr.started_at_unix,
            listened_ms: tr.accumulated_ms,
            completion_ratio,
            skipped,
        };

        if let Ok(db) = self.db.lock() {
            if db.record_play_session(&session).is_ok() {
                let _ = app.emit("plinth://stats-updated", true);
            }
        }
    }

    pub fn sync_preload_next(&self) {
        let stop_after_track = self
            .sleep_timer
            .lock()
            .map(|g| matches!(*g, SleepTimerState::EndOfTrack))
            .unwrap_or(false);
        if stop_after_track {
            self.engine.preload_next(None);
            return;
        }
        let next_id = self
            .queue
            .lock()
            .ok()
            .and_then(|mut q| q.peek_next_id());

        let next_spec = next_id.and_then(|id| {
            let db = self.db.lock().ok()?;
            let trk = db.get_track(&id).ok()??;
            Some(NextTrackSpec {
                track_id: trk.id,
                path: PathBuf::from(trk.path),
                rg_track_db: trk.replay_gain_track_db,
                rg_album_db: trk.replay_gain_album_db,
            })
        });
        self.engine.preload_next(next_spec);
    }

    pub fn queue_snapshot(&self) -> Result<QueueSnapshot, String> {
        let (ids, current_index, shuffle, repeat_mode) = {
            let q = self.queue.lock().map_err(|e| e.to_string())?;
            (q.items.clone(), q.current_index, q.shuffle, q.repeat_mode)
        };
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let mut tracks = Vec::with_capacity(ids.len());
        let mut adjusted_current = None;
        for (orig_idx, id) in ids.into_iter().enumerate() {
            if let Ok(Some(trk)) = db.get_track(&id) {
                if current_index == Some(orig_idx) {
                    adjusted_current = Some(tracks.len());
                }
                tracks.push(trk);
            }
        }
        if adjusted_current.is_none() && !tracks.is_empty() {
            if let Some(orig) = current_index {
                adjusted_current = Some(orig.min(tracks.len() - 1));
            }
        }
        Ok(QueueSnapshot {
            tracks,
            current_index: adjusted_current,
            shuffle,
            repeat_mode,
        })
    }

    pub fn sync_media_controls(&self, snap: &PlaybackSnapshot, track_opt: Option<&TrackMeta>) {
        if let Ok(mut media) = self.media.lock() {
            let mut apply_track = |trk: &TrackMeta| {
                let hash_opt = trk.cover_hash.as_deref();
                let cover_bytes = if media.needs_cover_push(hash_opt) {
                    hash_opt.and_then(|h| {
                        self.db
                            .lock()
                            .ok()
                            .and_then(|db| db.get_cover_bytes(h).ok().flatten())
                            .map(|(_, bytes)| bytes)
                    })
                } else {
                    None
                };
                media.set_metadata_with_cover(
                    &trk.title,
                    &trk.artist,
                    &trk.album,
                    trk.duration_ms,
                    hash_opt,
                    cover_bytes,
                );
            };

            if let Some(trk) = track_opt {
                apply_track(trk);
            } else if let Some(ref tid) = snap.track_id {
                if let Some(trk) = self.db.lock().ok().and_then(|db| db.get_track(tid).ok().flatten()) {
                    apply_track(&trk);
                }
            }
            media.set_playback(snap.status, snap.position_ms);
        }
    }

    pub fn handle_track_transition(&self, app: &AppHandle, new_track_id: &str) {
        self.flush_play_tracker(app, true);
        if let Ok(db) = self.db.lock() {
            if let Ok(Some(trk)) = db.get_track(new_track_id) {
                self.start_play_tracker(&trk.id, trk.duration_ms, true);
            }
        }

        if self.consume_end_of_track_sleep(app) {
            return;
        }
        if let Ok(mut q) = self.queue.lock() {
            let expected = q.peek_next_index();
            if let Some(exp_idx) = expected {
                if q.items.get(exp_idx).map(String::as_str) == Some(new_track_id) {
                    q.current_index = Some(exp_idx);
                    q.pending_shuffle_next = None;
                } else if let Some(pos) = q.items.iter().position(|id| id == new_track_id) {
                    q.current_index = Some(pos);
                    q.pending_shuffle_next = None;
                }
            } else if let Some(pos) = q.items.iter().position(|id| id == new_track_id) {
                q.current_index = Some(pos);
                q.pending_shuffle_next = None;
            }
        }
        self.sync_preload_next();
        let snap = self.engine.snapshot();
        self.sync_media_controls(&snap, None);
        if let Ok(qsnap) = self.queue_snapshot() {
            let _ = app.emit("plinth://queue", &qsnap);
        }
        let _ = app.emit("plinth://playback", &snap);
    }

    pub fn handle_track_ended(&self, app: &AppHandle) {
        self.flush_play_tracker(app, true);
        if self.consume_end_of_track_sleep(app) {
            return;
        }
        let next_id = self.queue.lock().ok().and_then(|mut q| q.advance_next());
        if let Some(id) = next_id {
            let _ = self.play_track_id(app, &id);
            if let Ok(qsnap) = self.queue_snapshot() {
                let _ = app.emit("plinth://queue", &qsnap);
            }
        } else {
            let snap = self.engine.snapshot();
            self.sync_media_controls(
                &PlaybackSnapshot {
                    status: PlaybackStatus::Stopped,
                    ..snap.clone()
                },
                None,
            );
            let _ = app.emit("plinth://playback", &snap);
        }
    }

    fn consume_end_of_track_sleep(&self, app: &AppHandle) -> bool {
        let triggered = if let Ok(mut guard) = self.sleep_timer.lock() {
            if matches!(*guard, SleepTimerState::EndOfTrack) {
                *guard = SleepTimerState::Off;
                true
            } else {
                false
            }
        } else {
            false
        };
        if triggered {
            self.engine.pause();
            let snap = self.engine.snapshot();
            self.sync_media_controls(&snap, None);
            let _ = app.emit("plinth://playback", &snap);
            let _ = app.emit("plinth://sleep-timer", SleepTimerState::Off.to_status());
        }
        triggered
    }

    pub fn poll_sleep_timer(&self, app: &AppHandle) {
        let mut expired = false;
        let status = if let Ok(mut guard) = self.sleep_timer.lock() {
            if let SleepTimerState::Until(deadline) = *guard {
                if Instant::now() >= deadline {
                    *guard = SleepTimerState::Off;
                    expired = true;
                }
            }
            guard.to_status()
        } else {
            return;
        };

        if expired {
            self.engine.pause();
            let snap = self.engine.snapshot();
            self.sync_media_controls(&snap, None);
            let _ = app.emit("plinth://playback", &snap);
            let _ = app.emit("plinth://sleep-timer", &status);
        } else if status.mode == "minutes" {
            let _ = app.emit("plinth://sleep-timer", &status);
        }
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
