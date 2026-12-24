use crate::EqBand;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

pub const DEFAULT_EQ_FREQS: [f32; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Full 10-band parametric/graphic equalizer configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqConfig {
    pub enabled: bool,
    pub preamp_db: f32,
    pub bands: Vec<EqBand>,
}

impl Default for EqConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preamp_db: 0.0,
            bands: DEFAULT_EQ_FREQS
                .iter()
                .map(|&freq_hz| EqBand {
                    freq_hz,
                    gain_db: 0.0,
                    q: 1.414,
                })
                .collect(),
        }
    }
}

/// Named equalizer preset returned to the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqPreset {
    pub name: String,
    pub preamp_db: f32,
    pub bands: Vec<EqBand>,
    pub built_in: bool,
}

pub fn built_in_eq_presets() -> Vec<EqPreset> {
    let make = |name: &str, preamp_db: f32, gains: [f32; 10]| EqPreset {
        name: name.to_string(),
        preamp_db,
        bands: DEFAULT_EQ_FREQS
            .iter()
            .zip(gains)
            .map(|(&freq_hz, gain_db)| EqBand {
                freq_hz,
                gain_db,
                q: 1.414,
            })
            .collect(),
        built_in: true,
    };

    vec![
        make("Flat", 0.0, [0.0; 10]),
        make("Bass Boost", -2.0, [4.5, 4.0, 2.5, 1.0, 0.0, 0.0, 0.5, 1.0, 1.5, 1.0]),
        make("Warm Tape", -1.5, [2.5, 2.0, 1.2, 0.5, 0.0, -0.5, -0.8, -1.2, -1.8, -2.5]),
        make("Studio Vocal", -1.0, [-2.0, -1.5, -0.5, 0.5, 1.5, 2.5, 3.0, 2.0, 0.5, -0.5]),
        make("Late Night", -2.0, [3.0, 2.5, 1.0, 0.0, -0.5, -0.5, 0.0, 1.0, 2.0, 1.5]),
        make("Acoustic Room", -1.0, [1.5, 1.0, 0.0, -0.8, 0.5, 1.0, 1.5, 1.2, 1.0, 0.8]),
    ]
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl BiquadCoeffs {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn peaking(freq_hz: f32, q: f32, gain_db: f32, sample_rate: f32) -> Self {
        if gain_db.abs() < 0.01 || freq_hz >= sample_rate * 0.49 {
            return Self::unity();
        }
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let cos_w0 = w0.cos();

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn low_shelf(freq_hz: f32, gain_db: f32, sample_rate: f32) -> Self {
        if gain_db.abs() < 0.01 || freq_hz >= sample_rate * 0.49 {
            return Self::unity();
        }
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * (sin_w0 / 2.0) * 2.0f32.sqrt();

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn high_shelf(freq_hz: f32, gain_db: f32, sample_rate: f32) -> Self {
        if gain_db.abs() < 0.01 || freq_hz >= sample_rate * 0.49 {
            return Self::unity();
        }
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * (sin_w0 / 2.0) * 2.0f32.sqrt();

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

/// Real-time allocation-free stereo biquad filter bank.
pub struct StereoBiquadBank {
    enabled: bool,
    preamp_gain: f32,
    coeffs: Vec<BiquadCoeffs>,
    states: Vec<BiquadState>,
}

impl Default for StereoBiquadBank {
    fn default() -> Self {
        Self {
            enabled: false,
            preamp_gain: 1.0,
            coeffs: Vec::new(),
            states: Vec::new(),
        }
    }
}

impl StereoBiquadBank {
    pub fn configure(&mut self, config: &EqConfig, sample_rate: f32) {
        self.enabled = config.enabled;
        self.preamp_gain = 10.0f32.powf(config.preamp_db.clamp(-18.0, 12.0) / 20.0);
        let sr = sample_rate.max(8000.0);
        let len = config.bands.len();
        self.coeffs.clear();
        for (idx, band) in config.bands.iter().enumerate() {
            let gain = band.gain_db.clamp(-12.0, 12.0);
            let c = if idx == 0 {
                BiquadCoeffs::low_shelf(band.freq_hz, gain, sr)
            } else if idx + 1 == len {
                BiquadCoeffs::high_shelf(band.freq_hz, gain, sr)
            } else {
                BiquadCoeffs::peaking(band.freq_hz, band.q, gain, sr)
            };
            self.coeffs.push(c);
        }
        if self.states.len() != len {
            self.states.resize(len, BiquadState::default());
        }
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        if !self.enabled || self.coeffs.is_empty() {
            return (in_l, in_r);
        }
        let mut l = in_l * self.preamp_gain;
        let mut r = in_r * self.preamp_gain;

        for (c, st) in self.coeffs.iter().zip(self.states.iter_mut()) {
            let out_l = c.b0 * l + st.z1_l;
            st.z1_l = c.b1 * l - c.a1 * out_l + st.z2_l;
            st.z2_l = c.b2 * l - c.a2 * out_l;
            l = out_l;

            let out_r = c.b0 * r + st.z1_r;
            st.z1_r = c.b1 * r - c.a1 * out_r + st.z2_r;
            st.z2_r = c.b2 * r - c.a2 * out_r;
            r = out_r;
        }

        (soft_clip(l), soft_clip(r))
    }
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    if x.abs() <= 0.98 {
        x
    } else {
        x.tanh()
    }
}

/// Pure-Rust Hann-windowed WSOLA overlap-add stereo time stretcher.
/// Used when `SpeedPitchMode::Independent` decouples tempo from pitch shift.
pub struct StereoTimeStretcher {
    window_frames: usize,
    syn_hop: usize,
    search_radius: usize,
    hann: Vec<f32>,
    input: Vec<f32>,
    nominal_pos: f64,
    overlap: Vec<f32>,
    initialized: bool,
}

impl StereoTimeStretcher {
    pub fn new(sample_rate: u32) -> Self {
        let half = ((sample_rate as usize * 20) / 1000).max(128);
        let window_frames = half * 2;
        let search_radius = ((sample_rate as usize * 8) / 1000).max(24);
        let hann = (0..window_frames)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / window_frames as f32).cos()))
            .collect();
        Self {
            window_frames,
            syn_hop: half,
            search_radius,
            hann,
            input: Vec::new(),
            nominal_pos: 0.0,
            overlap: vec![0.0; half * 2],
            initialized: false,
        }
    }

    pub fn reset(&mut self) {
        self.input.clear();
        self.nominal_pos = 0.0;
        self.overlap.fill(0.0);
        self.initialized = false;
    }

    pub fn process(&mut self, stereo_in: &[f32], stretch_ratio: f64, out: &mut Vec<f32>) {
        if stereo_in.is_empty() {
            return;
        }
        self.input.extend_from_slice(stereo_in);

        let ratio = stretch_ratio.clamp(0.25, 4.0);
        let ana_hop = self.syn_hop as f64 / ratio;
        let needed_ahead = self.window_frames + self.search_radius + 4;

        loop {
            let total_in_frames = self.input.len() / 2;
            let nom = self.nominal_pos.round() as isize;
            if nom < 0 || (nom as usize + needed_ahead) > total_in_frames {
                break;
            }
            let nom_u = nom as usize;

            if !self.initialized {
                for i in 0..self.syn_hop {
                    let s = nom_u + i;
                    out.push(self.input[s * 2]);
                    out.push(self.input[s * 2 + 1]);
                }
                for i in 0..self.syn_hop {
                    let s = nom_u + self.syn_hop + i;
                    let w = self.hann[self.syn_hop + i];
                    self.overlap[i * 2] = self.input[s * 2] * w;
                    self.overlap[i * 2 + 1] = self.input[s * 2 + 1] * w;
                }
                self.initialized = true;
                self.nominal_pos += ana_hop;
                continue;
            }

            let min_start = nom_u.saturating_sub(self.search_radius);
            let max_start = (nom_u + self.search_radius).min(total_in_frames - self.window_frames);

            let mut best_start = nom_u.clamp(min_start, max_start);
            let mut best_score = f32::NEG_INFINITY;
            // Search at stride 2 for low CPU overhead while retaining phase alignment.
            let mut cand = min_start;
            while cand <= max_start {
                let mut score = 0.0f32;
                let mut i = 0;
                while i < self.syn_hop {
                    let s = cand + i;
                    let w = self.hann[i];
                    score += self.overlap[i * 2] * (self.input[s * 2] * w)
                        + self.overlap[i * 2 + 1] * (self.input[s * 2 + 1] * w);
                    i += 2;
                }
                if score > best_score {
                    best_score = score;
                    best_start = cand;
                }
                cand += 2;
            }

            for i in 0..self.syn_hop {
                let s = best_start + i;
                let w = self.hann[i];
                out.push(self.overlap[i * 2] + self.input[s * 2] * w);
                out.push(self.overlap[i * 2 + 1] + self.input[s * 2 + 1] * w);
            }

            for i in 0..self.syn_hop {
                let s = best_start + self.syn_hop + i;
                let w = self.hann[self.syn_hop + i];
                self.overlap[i * 2] = self.input[s * 2] * w;
                self.overlap[i * 2 + 1] = self.input[s * 2 + 1] * w;
            }

            self.nominal_pos += ana_hop;
            let safe_drop = (self.nominal_pos.floor() as usize).saturating_sub(self.search_radius + 4);
            if safe_drop >= self.syn_hop * 2 {
                self.input.drain(..safe_drop * 2);
                self.nominal_pos -= safe_drop as f64;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biquad_bank_boosts_target_band_and_stays_finite() {
        let mut bank = StereoBiquadBank::default();
        let mut cfg = EqConfig {
            enabled: true,
            preamp_db: 0.0,
            ..Default::default()
        };
        // Boost 1 kHz band (index 5) by +6 dB.
        cfg.bands[5].gain_db = 6.0;
        bank.configure(&cfg, 44_100.0);

        let mut in_rms = 0.0f32;
        let mut out_rms = 0.0f32;
        for n in 0..4096 {
            let s = 0.25 * (2.0 * PI * 1000.0 * n as f32 / 44_100.0).sin();
            let (ol, or) = bank.process_sample(s, s);
            assert!(ol.is_finite() && or.is_finite());
            if n > 512 {
                in_rms += s * s;
                out_rms += ol * ol;
            }
        }
        assert!(out_rms > in_rms * 2.5, "expected ~+6dB power boost at 1kHz");
    }

    #[test]
    fn wsola_time_stretcher_scales_duration_cleanly() {
        let sr = 44_100u32;
        let frames = sr as usize; // 1.0 sec
        let mut input = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let s = 0.35 * (2.0 * PI * 330.0 * n as f32 / sr as f32).sin();
            input.push(s);
            input.push(s);
        }

        let mut stretcher = StereoTimeStretcher::new(sr);
        let mut out_slow = Vec::new();
        stretcher.process(&input, 1.5, &mut out_slow);
        let out_slow_frames = out_slow.len() / 2;
        assert!(out_slow.iter().all(|s| s.is_finite()));
        assert!(
            (55_000..=68_000).contains(&out_slow_frames),
            "expected ~66k frames at 1.5x stretch, got {out_slow_frames}"
        );

        stretcher.reset();
        let mut out_fast = Vec::new();
        stretcher.process(&input, 0.75, &mut out_fast);
        let out_fast_frames = out_fast.len() / 2;
        assert!(out_fast.iter().all(|s| s.is_finite()));
        assert!(
            (25_000..=35_000).contains(&out_fast_frames),
            "expected ~33k frames at 0.75x stretch, got {out_fast_frames}"
        );
    }
}
