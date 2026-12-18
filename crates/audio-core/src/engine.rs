use crate::decoder::OpenedStream;
use crate::dsp::{EqConfig, StereoBiquadBank, StereoTimeStretcher};
use crate::{AudioError, PlaybackSnapshot, PlaybackStatus, ReplayGainMode, SpeedPitchMode, VuLevels};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use crossbeam_channel::{unbounded, Receiver, Sender};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use symphonia::core::io::MediaSource;

#[derive(Debug, Clone)]
pub enum EngineEvent {
    TrackTransitioned { track_id: String },
    TrackEnded,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct NextTrackSpec {
    pub track_id: String,
    pub path: PathBuf,
    pub rg_track_db: Option<f32>,
    pub rg_album_db: Option<f32>,
}

enum DecoderCmd {
    LoadAndPlay {
        path: PathBuf,
        duration_ms: u64,
        rg_track_db: Option<f32>,
        rg_album_db: Option<f32>,
    },
    LoadSourceAndPlay {
        source: Box<dyn MediaSource>,
        hint_ext: Option<String>,
        duration_ms: u64,
        rg_track_db: Option<f32>,
        rg_album_db: Option<f32>,
    },
    PreloadNext(Option<NextTrackSpec>),
    SeekMs(u64),
    Stop,
}

struct PendingTransition {
    boundary_frames: u64,
    track_id: String,
    duration_ms: u64,
    start_offset_ms: u64,
    rg_track_db: Option<f32>,
    rg_album_db: Option<f32>,
}

struct SharedState {
    is_playing: AtomicBool,
    muted: AtomicBool,
    gapless: AtomicBool,
    flush_ring: AtomicBool,
    volume_db_bits: AtomicU32,
    speed_bits: AtomicU32,
    pitch_bits: AtomicU32,
    mode_u8: AtomicU8,        // 0 = Varispeed, 1 = Independent
    replay_gain_u8: AtomicU8, // 0 = Off, 1 = Track, 2 = Album
    rg_track_bits: AtomicU32, // NaN when absent
    rg_album_bits: AtomicU32, // NaN when absent
    crossfade_ms: AtomicU32,

    eq_version: AtomicU64,
    eq_config: Mutex<EqConfig>,

    current_track_id: Mutex<Option<String>>,
    duration_ms: AtomicU64,
    output_rate: AtomicU32,
    played_frames: AtomicU64,
    played_source_us: AtomicU64,
    seek_base_ms: AtomicU64,

    vu_left_bits: AtomicU32,
    vu_right_bits: AtomicU32,
    vu_left_peak_bits: AtomicU32,
    vu_right_peak_bits: AtomicU32,

    transitions: Mutex<VecDeque<PendingTransition>>,
    events: Mutex<VecDeque<EngineEvent>>,
}

impl SharedState {
    fn new(output_rate: u32) -> Self {
        let floor_bits = (-60.0f32).to_bits();
        let nan_bits = f32::NAN.to_bits();
        Self {
            is_playing: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            gapless: AtomicBool::new(true),
            flush_ring: AtomicBool::new(false),
            volume_db_bits: AtomicU32::new((-6.0f32).to_bits()),
            speed_bits: AtomicU32::new(1.0f32.to_bits()),
            pitch_bits: AtomicU32::new(0.0f32.to_bits()),
            mode_u8: AtomicU8::new(0),
            replay_gain_u8: AtomicU8::new(1),
            rg_track_bits: AtomicU32::new(nan_bits),
            rg_album_bits: AtomicU32::new(nan_bits),
            crossfade_ms: AtomicU32::new(0),
            eq_version: AtomicU64::new(1),
            eq_config: Mutex::new(EqConfig::default()),
            current_track_id: Mutex::new(None),
            duration_ms: AtomicU64::new(0),
            output_rate: AtomicU32::new(output_rate),
            played_frames: AtomicU64::new(0),
            played_source_us: AtomicU64::new(0),
            seek_base_ms: AtomicU64::new(0),
            vu_left_bits: AtomicU32::new(floor_bits),
            vu_right_bits: AtomicU32::new(floor_bits),
            vu_left_peak_bits: AtomicU32::new(floor_bits),
            vu_right_peak_bits: AtomicU32::new(floor_bits),
            transitions: Mutex::new(VecDeque::new()),
            events: Mutex::new(VecDeque::new()),
        }
    }

    fn set_replay_gain_values(&self, track_db: Option<f32>, album_db: Option<f32>) {
        self.rg_track_bits.store(
            track_db.unwrap_or(f32::NAN).to_bits(),
            Ordering::Relaxed,
        );
        self.rg_album_bits.store(
            album_db.unwrap_or(f32::NAN).to_bits(),
            Ordering::Relaxed,
        );
    }

    fn speed_pitch_mode(&self) -> SpeedPitchMode {
        if self.mode_u8.load(Ordering::Relaxed) == 1 {
            SpeedPitchMode::Independent
        } else {
            SpeedPitchMode::Varispeed
        }
    }

    fn replay_gain_mode(&self) -> ReplayGainMode {
        match self.replay_gain_u8.load(Ordering::Relaxed) {
            0 => ReplayGainMode::Off,
            2 => ReplayGainMode::Album,
            _ => ReplayGainMode::Track,
        }
    }

    fn push_event(&self, ev: EngineEvent) {
        if let Ok(mut q) = self.events.lock() {
            q.push_back(ev);
        }
    }
}

pub struct AudioEngine {
    shared: Arc<SharedState>,
    cmd_tx: Sender<DecoderCmd>,
    _audio_shutdown_tx: Sender<()>,
}

impl AudioEngine {
    pub fn new() -> Result<Self, AudioError> {
        let rb = HeapRb::<f32>::new(48_000 * 2 / 4);
        let (prod, cons) = rb.split();
        let shared = Arc::new(SharedState::new(44_100));

        let (ready_tx, ready_rx) = unbounded::<(u32, bool)>();
        let (shutdown_tx, shutdown_rx) = unbounded::<()>();
        let shared_audio = Arc::clone(&shared);

        thread::Builder::new()
            .name("plinth-cpal-host".into())
            .spawn(move || {
                let host = cpal::default_host();
                let stream_opt = host.default_output_device().and_then(|device| {
                    let supported = device.default_output_config().ok()?;
                    let sample_format = supported.sample_format();
                    let rate = supported.sample_rate().0;
                    let channels = supported.channels().max(1);
                    let config: StreamConfig = supported.into();
                    let mut cons = cons;
                    let s = Arc::clone(&shared_audio);
                    let mut eq = StereoBiquadBank::default();
                    let mut local_eq_ver = 0u64;

                    let stream = match sample_format {
                        SampleFormat::F32 => device.build_output_stream(
                            &config,
                            move |data: &mut [f32], _| {
                                write_audio_f32(
                                    data,
                                    channels,
                                    rate,
                                    &mut cons,
                                    &s,
                                    &mut eq,
                                    &mut local_eq_ver,
                                )
                            },
                            |err| eprintln!("cpal error: {err}"),
                            None,
                        ),
                        SampleFormat::I16 => device.build_output_stream(
                            &config,
                            move |data: &mut [i16], _| {
                                let mut tmp = vec![0.0f32; data.len()];
                                write_audio_f32(
                                    &mut tmp,
                                    channels,
                                    rate,
                                    &mut cons,
                                    &s,
                                    &mut eq,
                                    &mut local_eq_ver,
                                );
                                for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                                    *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                                }
                            },
                            |err| eprintln!("cpal error: {err}"),
                            None,
                        ),
                        SampleFormat::U16 => device.build_output_stream(
                            &config,
                            move |data: &mut [u16], _| {
                                let mut tmp = vec![0.0f32; data.len()];
                                write_audio_f32(
                                    &mut tmp,
                                    channels,
                                    rate,
                                    &mut cons,
                                    &s,
                                    &mut eq,
                                    &mut local_eq_ver,
                                );
                                for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                                    *dst = ((src.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32)
                                        as u16;
                                }
                            },
                            |err| eprintln!("cpal error: {err}"),
                            None,
                        ),
                        _ => return None,
                    }
                    .ok()?;

                    stream.play().ok()?;
                    Some((stream, rate))
                });

                if let Some((_stream, rate)) = stream_opt {
                    shared_audio.output_rate.store(rate, Ordering::Relaxed);
                    let _ = ready_tx.send((rate, true));
                    let _ = shutdown_rx.recv();
                } else {
                    let _ = ready_tx.send((44_100, false));
                }
            })
            .map_err(|e| AudioError::DeviceUnavailable(e.to_string()))?;

        let (initial_rate, has_output) = ready_rx.recv().unwrap_or((44_100, false));
        shared.output_rate.store(initial_rate, Ordering::Relaxed);

        let (cmd_tx, cmd_rx) = unbounded::<DecoderCmd>();
        let shared_dec = Arc::clone(&shared);
        thread::Builder::new()
            .name("plinth-decoder".into())
            .spawn(move || decoder_loop(cmd_rx, prod, shared_dec, has_output))
            .map_err(|e| AudioError::Decode(e.to_string()))?;

        Ok(Self {
            shared,
            cmd_tx,
            _audio_shutdown_tx: shutdown_tx,
        })
    }

    pub fn load_and_play(
        &self,
        track_id: String,
        path: PathBuf,
        duration_ms: u64,
        rg_track_db: Option<f32>,
        rg_album_db: Option<f32>,
    ) -> Result<(), AudioError> {
        if let Ok(mut guard) = self.shared.current_track_id.lock() {
            *guard = Some(track_id);
        }
        self.shared.duration_ms.store(duration_ms, Ordering::Relaxed);
        self.shared.seek_base_ms.store(0, Ordering::Relaxed);
        self.shared.played_frames.store(0, Ordering::Relaxed);
        self.shared.played_source_us.store(0, Ordering::Relaxed);
        self.shared.set_replay_gain_values(rg_track_db, rg_album_db);
        self.shared.is_playing.store(true, Ordering::Relaxed);
        self.shared.flush_ring.store(true, Ordering::Release);
        if let Ok(mut tr) = self.shared.transitions.lock() {
            tr.clear();
        }
        self.cmd_tx
            .send(DecoderCmd::LoadAndPlay {
                path,
                duration_ms,
                rg_track_db,
                rg_album_db,
            })
            .map_err(|e| AudioError::Decode(e.to_string()))
    }

    pub fn load_and_play_source(
        &self,
        track_id: String,
        source: Box<dyn MediaSource>,
        hint_ext: Option<String>,
        duration_ms: u64,
        rg_track_db: Option<f32>,
        rg_album_db: Option<f32>,
    ) -> Result<(), AudioError> {
        if let Ok(mut guard) = self.shared.current_track_id.lock() {
            *guard = Some(track_id);
        }
        self.shared.duration_ms.store(duration_ms, Ordering::Relaxed);
        self.shared.seek_base_ms.store(0, Ordering::Relaxed);
        self.shared.played_frames.store(0, Ordering::Relaxed);
        self.shared.played_source_us.store(0, Ordering::Relaxed);
        self.shared.set_replay_gain_values(rg_track_db, rg_album_db);
        self.shared.is_playing.store(true, Ordering::Relaxed);
        self.shared.flush_ring.store(true, Ordering::Release);
        if let Ok(mut tr) = self.shared.transitions.lock() {
            tr.clear();
        }
        self.cmd_tx
            .send(DecoderCmd::LoadSourceAndPlay {
                source,
                hint_ext,
                duration_ms,
                rg_track_db,
                rg_album_db,
            })
            .map_err(|e| AudioError::Decode(e.to_string()))
    }

    pub fn preload_next(&self, next: Option<NextTrackSpec>) {
        let _ = self.cmd_tx.send(DecoderCmd::PreloadNext(next));
    }

    pub fn play(&self) {
        self.shared.is_playing.store(true, Ordering::Relaxed);
    }

    pub fn pause(&self) {
        self.shared.is_playing.store(false, Ordering::Relaxed);
    }

    pub fn toggle_play(&self) -> bool {
        let next = !self.shared.is_playing.load(Ordering::Relaxed);
        self.shared.is_playing.store(next, Ordering::Relaxed);
        next
    }

    pub fn stop(&self) {
        self.shared.is_playing.store(false, Ordering::Relaxed);
        self.shared.flush_ring.store(true, Ordering::Release);
        self.shared.seek_base_ms.store(0, Ordering::Relaxed);
        self.shared.played_frames.store(0, Ordering::Relaxed);
        self.shared.played_source_us.store(0, Ordering::Relaxed);
        self.shared.duration_ms.store(0, Ordering::Relaxed);
        if let Ok(mut guard) = self.shared.current_track_id.lock() {
            *guard = None;
        }
        if let Ok(mut tr) = self.shared.transitions.lock() {
            tr.clear();
        }
        let _ = self.cmd_tx.send(DecoderCmd::Stop);
    }

    pub fn seek_ms(&self, ms: u64) {
        self.shared.seek_base_ms.store(ms, Ordering::Relaxed);
        self.shared.played_frames.store(0, Ordering::Relaxed);
        self.shared.played_source_us.store(0, Ordering::Relaxed);
        self.shared.flush_ring.store(true, Ordering::Release);
        if let Ok(mut tr) = self.shared.transitions.lock() {
            tr.clear();
        }
        let _ = self.cmd_tx.send(DecoderCmd::SeekMs(ms));
    }

    pub fn set_volume_db(&self, db: f32) {
        let clamped = db.clamp(-60.0, 0.0);
        self.shared
            .volume_db_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_speed(&self, speed: f32) {
        let clamped = speed.clamp(0.5, 2.0);
        self.shared
            .speed_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn set_pitch_semitones(&self, semitones: f32) {
        let clamped = semitones.clamp(-12.0, 12.0);
        self.shared
            .pitch_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn set_speed_pitch_mode(&self, mode: SpeedPitchMode) {
        let val = match mode {
            SpeedPitchMode::Varispeed => 0,
            SpeedPitchMode::Independent => 1,
        };
        self.shared.mode_u8.store(val, Ordering::Relaxed);
    }

    pub fn set_replay_gain_mode(&self, mode: ReplayGainMode) {
        let val = match mode {
            ReplayGainMode::Off => 0,
            ReplayGainMode::Track => 1,
            ReplayGainMode::Album => 2,
        };
        self.shared.replay_gain_u8.store(val, Ordering::Relaxed);
    }

    pub fn set_crossfade_ms(&self, ms: u32) {
        self.shared.crossfade_ms.store(ms.min(8000), Ordering::Relaxed);
    }

    pub fn set_gapless(&self, enabled: bool) {
        self.shared.gapless.store(enabled, Ordering::Relaxed);
    }

    pub fn set_eq_config(&self, config: EqConfig) {
        if let Ok(mut guard) = self.shared.eq_config.lock() {
            *guard = config;
            self.shared.eq_version.fetch_add(1, Ordering::Release);
        }
    }

    pub fn eq_config(&self) -> EqConfig {
        self.shared
            .eq_config
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        let track_id = self
            .shared
            .current_track_id
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let playing = self.shared.is_playing.load(Ordering::Relaxed);
        let status = if track_id.is_none() {
            PlaybackStatus::Stopped
        } else if playing {
            PlaybackStatus::Playing
        } else {
            PlaybackStatus::Paused
        };

        let speed = f32::from_bits(self.shared.speed_bits.load(Ordering::Relaxed));
        let elapsed_ms = self.shared.played_source_us.load(Ordering::Relaxed) / 1000;
        let duration_ms = self.shared.duration_ms.load(Ordering::Relaxed);
        let pos_ms = self
            .shared
            .seek_base_ms
            .load(Ordering::Relaxed)
            .saturating_add(elapsed_ms);
        let clamped_pos = if duration_ms > 0 {
            pos_ms.min(duration_ms)
        } else {
            pos_ms
        };

        let eq_enabled = self
            .shared
            .eq_config
            .lock()
            .map(|g| g.enabled)
            .unwrap_or(false);

        PlaybackSnapshot {
            status,
            track_id,
            position_ms: clamped_pos,
            duration_ms,
            volume_db: f32::from_bits(self.shared.volume_db_bits.load(Ordering::Relaxed)),
            muted: self.shared.muted.load(Ordering::Relaxed),
            speed,
            pitch_semitones: f32::from_bits(self.shared.pitch_bits.load(Ordering::Relaxed)),
            speed_pitch_mode: self.shared.speed_pitch_mode(),
            replay_gain: self.shared.replay_gain_mode(),
            crossfade_ms: self.shared.crossfade_ms.load(Ordering::Relaxed),
            gapless: self.shared.gapless.load(Ordering::Relaxed),
            eq_enabled,
        }
    }

    pub fn vu_levels(&self) -> VuLevels {
        VuLevels {
            left_db: f32::from_bits(self.shared.vu_left_bits.load(Ordering::Relaxed)),
            right_db: f32::from_bits(self.shared.vu_right_bits.load(Ordering::Relaxed)),
            left_peak_db: f32::from_bits(self.shared.vu_left_peak_bits.load(Ordering::Relaxed)),
            right_peak_db: f32::from_bits(self.shared.vu_right_peak_bits.load(Ordering::Relaxed)),
        }
    }

    pub fn drain_events(&self) -> Vec<EngineEvent> {
        let mut played = self.shared.played_frames.load(Ordering::Relaxed);
        let rate = self.shared.output_rate.load(Ordering::Relaxed).max(1) as u64;
        let speed = f32::from_bits(self.shared.speed_bits.load(Ordering::Relaxed)).clamp(0.5, 2.0);
        if let Ok(mut tr) = self.shared.transitions.lock() {
            while let Some(front) = tr.front() {
                if played >= front.boundary_frames {
                    if let Some(t) = tr.pop_front() {
                        if let Ok(mut guard) = self.shared.current_track_id.lock() {
                            *guard = Some(t.track_id.clone());
                        }
                        self.shared.duration_ms.store(t.duration_ms, Ordering::Relaxed);
                        self.shared.set_replay_gain_values(t.rg_track_db, t.rg_album_db);
                        self.shared.seek_base_ms.store(t.start_offset_ms, Ordering::Relaxed);
                        let overshoot = played.saturating_sub(t.boundary_frames);
                        let _ = self.shared.played_frames.fetch_update(
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                            |cur| Some(cur.saturating_sub(t.boundary_frames)),
                        );
                        let overshoot_us = ((overshoot as f64 * 1_000_000.0 * speed as f64)
                            / rate as f64)
                            .round() as u64;
                        self.shared
                            .played_source_us
                            .store(overshoot_us, Ordering::Relaxed);
                        played = overshoot;
                        self.shared
                            .push_event(EngineEvent::TrackTransitioned { track_id: t.track_id });
                    }
                } else {
                    break;
                }
            }
        }

        if let Ok(mut q) = self.shared.events.lock() {
            q.drain(..).collect()
        } else {
            Vec::new()
        }
    }
}

fn write_audio_f32<C: Consumer<Item = f32> + Observer>(
    out: &mut [f32],
    channels: u16,
    output_rate: u32,
    cons: &mut C,
    shared: &SharedState,
    eq: &mut StereoBiquadBank,
    local_eq_ver: &mut u64,
) {
    if shared.flush_ring.swap(false, Ordering::AcqRel) {
        while cons.try_pop().is_some() {}
    }

    let ver = shared.eq_version.load(Ordering::Acquire);
    if ver != *local_eq_ver {
        if let Ok(cfg) = shared.eq_config.try_lock() {
            eq.configure(&cfg, output_rate as f32);
            *local_eq_ver = ver;
        }
    }

    let playing = shared.is_playing.load(Ordering::Relaxed);
    if !playing {
        out.fill(0.0);
        decay_vu(shared);
        return;
    }

    let muted = shared.muted.load(Ordering::Relaxed);
    let vol_db = f32::from_bits(shared.volume_db_bits.load(Ordering::Relaxed));
    let rg_db = match shared.replay_gain_mode() {
        ReplayGainMode::Off => 0.0,
        ReplayGainMode::Track => {
            let v = f32::from_bits(shared.rg_track_bits.load(Ordering::Relaxed));
            if v.is_finite() { v } else { 0.0 }
        }
        ReplayGainMode::Album => {
            let v = f32::from_bits(shared.rg_album_bits.load(Ordering::Relaxed));
            let t = f32::from_bits(shared.rg_track_bits.load(Ordering::Relaxed));
            if v.is_finite() {
                v
            } else if t.is_finite() {
                t
            } else {
                0.0
            }
        }
    }
    .clamp(-18.0, 12.0);

    let gain = if muted || vol_db <= -59.0 {
        0.0
    } else {
        10.0f32.powf((vol_db + rg_db) / 20.0)
    };

    let ch = channels.max(1) as usize;
    let frames = out.len() / ch;
    let mut sum_l = 0.0f32;
    let mut sum_r = 0.0f32;
    let mut played_count = 0u64;

    for frame in out.chunks_exact_mut(ch) {
        let (raw_l, raw_r) = if cons.occupied_len() >= 2 {
            let l = cons.try_pop().unwrap_or(0.0);
            let r = cons.try_pop().unwrap_or(0.0);
            played_count += 1;
            (l, r)
        } else {
            (0.0, 0.0)
        };
        let (eq_l, eq_r) = eq.process_sample(raw_l, raw_r);
        let l = eq_l * gain;
        let r = eq_r * gain;
        frame[0] = l;
        if ch > 1 {
            frame[1] = r;
            for extra in &mut frame[2..] {
                *extra = 0.5 * (l + r);
            }
        }
        sum_l += l * l;
        sum_r += r * r;
    }

    if played_count > 0 {
        shared.played_frames.fetch_add(played_count, Ordering::Relaxed);
        let speed = f32::from_bits(shared.speed_bits.load(Ordering::Relaxed)).clamp(0.5, 2.0);
        let delta_us = ((played_count as f64 * 1_000_000.0 * speed as f64)
            / output_rate.max(1) as f64)
            .round() as u64;
        shared.played_source_us.fetch_add(delta_us, Ordering::Relaxed);
        let rms_l = (sum_l / frames as f32).sqrt().max(1e-6);
        let rms_r = (sum_r / frames as f32).sqrt().max(1e-6);
        let db_l = (20.0 * rms_l.log10()).clamp(-60.0, 3.0);
        let db_r = (20.0 * rms_r.log10()).clamp(-60.0, 3.0);
        shared.vu_left_bits.store(db_l.to_bits(), Ordering::Relaxed);
        shared.vu_right_bits.store(db_r.to_bits(), Ordering::Relaxed);

        let prev_pl = f32::from_bits(shared.vu_left_peak_bits.load(Ordering::Relaxed));
        let prev_pr = f32::from_bits(shared.vu_right_peak_bits.load(Ordering::Relaxed));
        let next_pl = db_l.max(prev_pl - 0.15).clamp(-60.0, 3.0);
        let next_pr = db_r.max(prev_pr - 0.15).clamp(-60.0, 3.0);
        shared
            .vu_left_peak_bits
            .store(next_pl.to_bits(), Ordering::Relaxed);
        shared
            .vu_right_peak_bits
            .store(next_pr.to_bits(), Ordering::Relaxed);
    } else if frames > 0 {
        decay_vu(shared);
    }
}

fn decay_vu(shared: &SharedState) {
    for (val_atom, peak_atom) in [
        (&shared.vu_left_bits, &shared.vu_left_peak_bits),
        (&shared.vu_right_bits, &shared.vu_right_peak_bits),
    ] {
        let cur = f32::from_bits(val_atom.load(Ordering::Relaxed));
        let pk = f32::from_bits(peak_atom.load(Ordering::Relaxed));
        val_atom.store((cur - 1.5).max(-60.0).to_bits(), Ordering::Relaxed);
        peak_atom.store((pk - 0.5).max(-60.0).to_bits(), Ordering::Relaxed);
    }
}

struct CrossfadeState {
    next_spec: NextTrackSpec,
    next_stream: OpenedStream,
    next_buf: Vec<f32>,
    fade_pos_frames: u64,
    fade_total_frames: u64,
}

fn wait_ring_flush(has_output: bool, shared: &SharedState) {
    if !has_output {
        return;
    }
    let deadline = Instant::now() + Duration::from_millis(40);
    while shared.flush_ring.load(Ordering::Acquire) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(2));
    }
}

fn handle_decoder_cmd(
    cmd: DecoderCmd,
    has_output: bool,
    current: &mut Option<OpenedStream>,
    crossfade: &mut Option<CrossfadeState>,
    preloaded_next: &mut Option<NextTrackSpec>,
    pending_samples: &mut Vec<f32>,
    pending_offset: &mut usize,
    pushed_frames: &mut u64,
    stretcher: &mut StereoTimeStretcher,
    shared: &SharedState,
) {
    match cmd {
        DecoderCmd::LoadAndPlay {
            path,
            duration_ms,
            rg_track_db,
            rg_album_db,
        } => {
            *crossfade = None;
            pending_samples.clear();
            *pending_offset = 0;
            *pushed_frames = 0;
            stretcher.reset();
            shared.set_replay_gain_values(rg_track_db, rg_album_db);
            wait_ring_flush(has_output, shared);
            match OpenedStream::open(&path) {
                Ok(stream) => {
                    if duration_ms == 0 && stream.duration_ms > 0 {
                        shared
                            .duration_ms
                            .store(stream.duration_ms, Ordering::Relaxed);
                    }
                    *current = Some(stream);
                }
                Err(e) => {
                    *current = None;
                    shared.is_playing.store(false, Ordering::Relaxed);
                    shared.push_event(EngineEvent::Error(e.to_string()));
                }
            }
        }
        DecoderCmd::LoadSourceAndPlay {
            source,
            hint_ext,
            duration_ms,
            rg_track_db,
            rg_album_db,
        } => {
            *crossfade = None;
            pending_samples.clear();
            *pending_offset = 0;
            *pushed_frames = 0;
            stretcher.reset();
            shared.set_replay_gain_values(rg_track_db, rg_album_db);
            wait_ring_flush(has_output, shared);
            match OpenedStream::open_source(source, hint_ext.as_deref()) {
                Ok(stream) => {
                    if duration_ms == 0 && stream.duration_ms > 0 {
                        shared
                            .duration_ms
                            .store(stream.duration_ms, Ordering::Relaxed);
                    }
                    *current = Some(stream);
                }
                Err(e) => {
                    *current = None;
                    shared.is_playing.store(false, Ordering::Relaxed);
                    shared.push_event(EngineEvent::Error(e.to_string()));
                }
            }
        }
        DecoderCmd::PreloadNext(next) => {
            *preloaded_next = next;
        }
        DecoderCmd::SeekMs(ms) => {
            *crossfade = None;
            pending_samples.clear();
            *pending_offset = 0;
            *pushed_frames = 0;
            stretcher.reset();
            wait_ring_flush(has_output, shared);
            if let Some(ref mut stream) = current {
                if let Err(e) = stream.seek_ms(ms) {
                    shared.push_event(EngineEvent::Error(e.to_string()));
                }
            }
        }
        DecoderCmd::Stop => {
            *current = None;
            *crossfade = None;
            pending_samples.clear();
            *pending_offset = 0;
            *pushed_frames = 0;
            stretcher.reset();
        }
    }
}

fn decode_processed_chunk(
    stream: &mut OpenedStream,
    out_rate: u32,
    shared: &SharedState,
    stretcher: &mut StereoTimeStretcher,
) -> Result<Option<Vec<f32>>, AudioError> {
    let speed = f32::from_bits(shared.speed_bits.load(Ordering::Relaxed)).clamp(0.5, 2.0);
    let pitch = f32::from_bits(shared.pitch_bits.load(Ordering::Relaxed)).clamp(-12.0, 12.0);
    let independent = shared.speed_pitch_mode() == SpeedPitchMode::Independent;

    if !independent || ((speed - 1.0).abs() < 1e-3 && pitch.abs() < 1e-2) {
        return stream.next_stereo_chunk(out_rate, speed);
    }

    let pitch_ratio = 2.0f64.powf(pitch as f64 / 12.0);
    let stretch_ratio = pitch_ratio / speed as f64;
    let mut stretched = Vec::new();
    while stretched.is_empty() {
        match stream.next_stereo_chunk(out_rate, pitch_ratio as f32)? {
            Some(chunk) => stretcher.process(&chunk, stretch_ratio, &mut stretched),
            None => return Ok(None),
        }
    }
    Ok(Some(stretched))
}

fn decoder_loop<P: Producer<Item = f32> + Observer>(
    cmd_rx: Receiver<DecoderCmd>,
    mut prod: P,
    shared: Arc<SharedState>,
    has_output: bool,
) {
    let mut current: Option<OpenedStream> = None;
    let mut crossfade: Option<CrossfadeState> = None;
    let mut preloaded_next: Option<NextTrackSpec> = None;
    let mut pending_samples: Vec<f32> = Vec::new();
    let mut pending_offset = 0usize;
    let mut pushed_frames: u64 = 0;
    let init_rate = shared.output_rate.load(Ordering::Relaxed).max(8000);
    let mut stretcher = StereoTimeStretcher::new(init_rate);
    let mut stretched_rate = init_rate;

    loop {
        if current.is_none() || !shared.is_playing.load(Ordering::Relaxed) {
            match cmd_rx.recv_timeout(Duration::from_millis(25)) {
                Ok(cmd) => handle_decoder_cmd(
                    cmd,
                    has_output,
                    &mut current,
                    &mut crossfade,
                    &mut preloaded_next,
                    &mut pending_samples,
                    &mut pending_offset,
                    &mut pushed_frames,
                    &mut stretcher,
                    &shared,
                ),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }

        while let Ok(cmd) = cmd_rx.try_recv() {
            handle_decoder_cmd(
                cmd,
                has_output,
                &mut current,
                &mut crossfade,
                &mut preloaded_next,
                &mut pending_samples,
                &mut pending_offset,
                &mut pushed_frames,
                &mut stretcher,
                &shared,
            );
        }

        if pending_offset < pending_samples.len() {
            let slice = &pending_samples[pending_offset..];
            let even_vacant = prod.vacant_len() & !1;
            let to_push = slice.len().min(even_vacant) & !1;
            let written = if to_push > 0 {
                prod.push_slice(&slice[..to_push])
            } else {
                0
            };
            pending_offset += written;
            pushed_frames += (written / 2) as u64;
            if pending_offset < pending_samples.len() {
                thread::sleep(Duration::from_millis(4));
                continue;
            }
            pending_samples.clear();
            pending_offset = 0;
        }

        if prod.vacant_len() < 4096 {
            thread::sleep(Duration::from_millis(4));
            continue;
        }

        let out_rate = shared.output_rate.load(Ordering::Relaxed).max(8000);
        if out_rate != stretched_rate {
            stretcher = StereoTimeStretcher::new(out_rate);
            stretched_rate = out_rate;
        }

        let Some(ref mut stream) = current else {
            continue;
        };

        // Start crossfade early if configured and approaching track end.
        let cf_ms = shared.crossfade_ms.load(Ordering::Relaxed);
        if cf_ms > 0 && shared.gapless.load(Ordering::Relaxed) && crossfade.is_none() {
            if let Some(rem) = stream.remaining_ms() {
                if rem <= cf_ms as u64 {
                    if let Some(spec) = preloaded_next.take() {
                        if let Ok(next_stream) = OpenedStream::open(&spec.path) {
                            let total_frames = ((cf_ms as u64 * out_rate as u64) / 1000).max(1);
                            crossfade = Some(CrossfadeState {
                                next_spec: spec,
                                next_stream,
                                next_buf: Vec::new(),
                                fade_pos_frames: 0,
                                fade_total_frames: total_frames,
                            });
                        }
                    }
                }
            }
        }

        match decode_processed_chunk(stream, out_rate, &shared, &mut stretcher) {
            Ok(Some(mut chunk)) => {
                if let Some(ref mut cf) = crossfade {
                    while cf.next_buf.len() < chunk.len() {
                        match cf.next_stream.next_stereo_chunk(out_rate, 1.0) {
                            Ok(Some(nchunk)) => cf.next_buf.extend_from_slice(&nchunk),
                            _ => break,
                        }
                    }

                    let mix_frames = (chunk.len() / 2).min(cf.next_buf.len() / 2);
                    for i in 0..mix_frames {
                        let t = (cf.fade_pos_frames as f32 / cf.fade_total_frames as f32).clamp(0.0, 1.0);
                        let g_out = (t * FRAC_PI_2).cos();
                        let g_in = (t * FRAC_PI_2).sin();
                        chunk[i * 2] = chunk[i * 2] * g_out + cf.next_buf[i * 2] * g_in;
                        chunk[i * 2 + 1] = chunk[i * 2 + 1] * g_out + cf.next_buf[i * 2 + 1] * g_in;
                        cf.fade_pos_frames += 1;
                    }
                    cf.next_buf.drain(..mix_frames * 2);

                    let mut leftover_next_buf: Option<Vec<f32>> = None;
                    if cf.fade_pos_frames >= cf.fade_total_frames {
                        let finished_cf = crossfade.take().unwrap();
                        let start_offset_ms = (finished_cf.fade_pos_frames * 1000) / out_rate as u64;
                        if let Ok(mut tr) = shared.transitions.lock() {
                            tr.push_back(PendingTransition {
                                boundary_frames: pushed_frames + (mix_frames as u64),
                                track_id: finished_cf.next_spec.track_id,
                                duration_ms: finished_cf.next_stream.duration_ms,
                                start_offset_ms,
                                rg_track_db: finished_cf.next_spec.rg_track_db,
                                rg_album_db: finished_cf.next_spec.rg_album_db,
                            });
                        }
                        if !finished_cf.next_buf.is_empty() {
                            leftover_next_buf = Some(finished_cf.next_buf);
                        }
                        pushed_frames = 0;
                        stretcher.reset();
                        current = Some(finished_cf.next_stream);
                    }

                    if let Some(extra) = leftover_next_buf {
                        chunk.extend_from_slice(&extra);
                    }
                }

                let even_vacant = prod.vacant_len() & !1;
                let to_push = chunk.len().min(even_vacant) & !1;
                let written = if to_push > 0 {
                    prod.push_slice(&chunk[..to_push])
                } else {
                    0
                };
                pushed_frames += (written / 2) as u64;
                if written < chunk.len() {
                    pending_samples = chunk;
                    pending_offset = written;
                }
            }
            Ok(None) => {
                if let Some(finished_cf) = crossfade.take() {
                    let start_offset_ms = (finished_cf.fade_pos_frames * 1000) / out_rate as u64;
                    if let Ok(mut tr) = shared.transitions.lock() {
                        tr.push_back(PendingTransition {
                            boundary_frames: pushed_frames,
                            track_id: finished_cf.next_spec.track_id,
                            duration_ms: finished_cf.next_stream.duration_ms,
                            start_offset_ms,
                            rg_track_db: finished_cf.next_spec.rg_track_db,
                            rg_album_db: finished_cf.next_spec.rg_album_db,
                        });
                    }
                    if !finished_cf.next_buf.is_empty() {
                        pending_samples = finished_cf.next_buf;
                        pending_offset = 0;
                    }
                    pushed_frames = 0;
                    stretcher.reset();
                    current = Some(finished_cf.next_stream);
                    continue;
                }

                if shared.gapless.load(Ordering::Relaxed) {
                    if let Some(spec) = preloaded_next.take() {
                        match OpenedStream::open(&spec.path) {
                            Ok(next_stream) => {
                                if let Ok(mut tr) = shared.transitions.lock() {
                                    tr.push_back(PendingTransition {
                                        boundary_frames: pushed_frames,
                                        track_id: spec.track_id,
                                        duration_ms: next_stream.duration_ms,
                                        start_offset_ms: 0,
                                        rg_track_db: spec.rg_track_db,
                                        rg_album_db: spec.rg_album_db,
                                    });
                                }
                                pushed_frames = 0;
                                stretcher.reset();
                                current = Some(next_stream);
                                continue;
                            }
                            Err(e) => {
                                shared.push_event(EngineEvent::Error(e.to_string()));
                            }
                        }
                    }
                }
                if has_output {
                    let mut preempted = false;
                    while !prod.is_empty() {
                        if !cmd_rx.is_empty() {
                            preempted = true;
                            break;
                        }
                        thread::sleep(Duration::from_millis(4));
                    }
                    if preempted {
                        continue;
                    }
                }
                current = None;
                shared.is_playing.store(false, Ordering::Relaxed);
                shared.push_event(EngineEvent::TrackEnded);
            }
            Err(e) => {
                current = None;
                crossfade = None;
                shared.is_playing.store(false, Ordering::Relaxed);
                shared.push_event(EngineEvent::Error(e.to_string()));
            }
        }
    }
}
