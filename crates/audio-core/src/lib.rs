mod decoder;
mod dsp;
mod engine;

pub use decoder::{extract_waveform_peaks, OpenedStream};
pub use dsp::{built_in_eq_presets, EqConfig, EqPreset};
pub use engine::{AudioEngine, EngineEvent, NextTrackSpec};
pub use symphonia::core::io::MediaSource;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by the audio playback and DSP engine.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("audio device unavailable: {0}")]
    DeviceUnavailable(String),
    #[error("unsupported or corrupt audio stream: {0}")]
    Decode(String),
}

/// Playback speed and pitch coupling behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpeedPitchMode {
    /// Linked speed & pitch (tape/turntable varispeed via resampling).
    #[default]
    Varispeed,
    /// Pitch-preserving time-stretch paired with independent semitone shift.
    Independent,
}

/// ReplayGain loudness normalization target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReplayGainMode {
    Off,
    #[default]
    Track,
    Album,
}

/// Transport state of the audio engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Technical stream properties surfaced in monospace hardware readouts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioFormatInfo {
    pub codec: String,
    pub sample_rate_hz: u32,
    pub bit_depth: Option<u8>,
    pub bitrate_kbps: u32,
    pub channels: u8,
    pub lossless: bool,
}

/// Single parametric/graphic biquad equalizer band.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqBand {
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

/// Real-time stereo RMS and peak-hold levels emitted for the VU meter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VuLevels {
    pub left_db: f32,
    pub right_db: f32,
    pub left_peak_db: f32,
    pub right_peak_db: f32,
}

impl Default for VuLevels {
    fn default() -> Self {
        Self {
            left_db: -60.0,
            right_db: -60.0,
            left_peak_db: -60.0,
            right_peak_db: -60.0,
        }
    }
}

/// Snapshot of active playback state emitted to the frontend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSnapshot {
    pub status: PlaybackStatus,
    pub track_id: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume_db: f32,
    pub muted: bool,
    pub speed: f32,
    pub pitch_semitones: f32,
    pub speed_pitch_mode: SpeedPitchMode,
    pub replay_gain: ReplayGainMode,
    pub crossfade_ms: u32,
    pub gapless: bool,
    pub eq_enabled: bool,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            track_id: None,
            position_ms: 0,
            duration_ms: 0,
            volume_db: -6.0,
            muted: false,
            speed: 1.0,
            pitch_semitones: 0.0,
            speed_pitch_mode: SpeedPitchMode::Varispeed,
            replay_gain: ReplayGainMode::Track,
            crossfade_ms: 0,
            gapless: true,
            eq_enabled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn write_test_wav(path: &std::path::Path, sample_rate: u32, secs: f32) {
        let num_frames = (sample_rate as f32 * secs) as u32;
        let data_bytes = num_frames * 4;
        let mut f = File::create(path).expect("create wav");
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();

        for n in 0..num_frames {
            let amp = (0.45
                * ((n as f32 * 440.0 * 2.0 * std::f32::consts::PI) / sample_rate as f32).sin())
            .clamp(-1.0, 1.0);
            let sample = (amp * i16::MAX as f32) as i16;
            f.write_all(&sample.to_le_bytes()).unwrap();
            f.write_all(&sample.to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn default_snapshot_serializes_cleanly() {
        let snap = PlaybackSnapshot::default();
        assert_eq!(snap.status, PlaybackStatus::Stopped);
        assert_eq!(snap.speed_pitch_mode, SpeedPitchMode::Varispeed);
        assert!(snap.gapless);

        let json = serde_json::to_string(&snap).expect("serialize snapshot");
        let parsed: PlaybackSnapshot = serde_json::from_str(&json).expect("deserialize snapshot");
        assert_eq!(parsed, snap);
    }

    #[test]
    fn waveform_extraction_and_stream_decode_work() {
        let wav_path = std::env::temp_dir().join("plinth_test_tone_p3.wav");
        write_test_wav(&wav_path, 44_100, 0.5);

        let stream = OpenedStream::open(&wav_path).expect("open wav");
        assert_eq!(stream.sample_rate, 44_100);
        assert_eq!(stream.channels, 2);
        assert!(stream.duration_ms >= 490 && stream.duration_ms <= 510);

        let peaks = extract_waveform_peaks(&wav_path, 88).expect("extract peaks");
        assert_eq!(peaks.len(), 88);
        assert!(peaks.iter().all(|&p| (0.12..=1.0).contains(&p)));

        let engine = AudioEngine::new().expect("create audio engine");
        engine
            .load_and_play("demo-wav".into(), wav_path.clone(), 500, None, None)
            .expect("load_and_play wav");
        std::thread::sleep(std::time::Duration::from_millis(80));
        let snap = engine.snapshot();
        assert_eq!(snap.status, PlaybackStatus::Playing);
        assert_eq!(snap.track_id.as_deref(), Some("demo-wav"));
        let vu = engine.vu_levels();
        assert!(vu.left_db.is_finite() && vu.right_db.is_finite());
        engine.stop();
        assert_eq!(engine.snapshot().status, PlaybackStatus::Stopped);

        let _ = std::fs::remove_file(&wav_path);
    }
}
