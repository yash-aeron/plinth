use crate::AudioError;
use std::fs::File;
use std::path::Path;
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub struct OpenedStream {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    pub sample_rate: u32,
    pub channels: usize,
    pub duration_ms: u64,
    decoded_src_frames: u64,
    sample_buf: Option<SampleBuffer<f32>>,
    resample_phase: f64,
    prev_l: f32,
    prev_r: f32,
    has_prev: bool,
}

impl OpenedStream {
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        let file = File::open(path).map_err(|e| AudioError::Decode(e.to_string()))?;
        let ext = path.extension().and_then(|e| e.to_str());
        Self::open_source(Box::new(file), ext)
    }

    pub fn open_source(source: Box<dyn MediaSource>, hint_ext: Option<&str>) -> Result<Self, AudioError> {
        let mss = MediaSourceStream::new(source, Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = hint_ext {
            hint.with_extension(ext);
        }

        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
            .map_err(|e| AudioError::Decode(e.to_string()))?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| AudioError::Decode("no supported audio track found".into()))?;

        let track_id = track.id;
        let sample_rate = track.codec_params.sample_rate.unwrap_or(44_100);
        let channels = track
            .codec_params
            .channels
            .map(|c| c.count())
            .unwrap_or(2)
            .max(1);
        let duration_ms = match (track.codec_params.n_frames, track.codec_params.time_base) {
            (Some(frames), Some(tb)) => {
                let t = tb.calc_time(frames);
                t.seconds
                    .saturating_mul(1000)
                    .saturating_add((t.frac * 1000.0).round() as u64)
            }
            (Some(frames), None) => frames.saturating_mul(1000) / sample_rate.max(1) as u64,
            _ => 0,
        };

        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| AudioError::Decode(e.to_string()))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration_ms,
            decoded_src_frames: 0,
            sample_buf: None,
            resample_phase: 0.0,
            prev_l: 0.0,
            prev_r: 0.0,
            has_prev: false,
        })
    }

    pub fn seek_ms(&mut self, ms: u64) -> Result<(), AudioError> {
        let time = Time::from(Duration::from_millis(ms));
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| AudioError::Decode(e.to_string()))?;
        self.decoder.reset();
        self.decoded_src_frames = ms.saturating_mul(self.sample_rate.max(1) as u64) / 1000;
        self.resample_phase = 0.0;
        self.has_prev = false;
        Ok(())
    }

    pub fn remaining_ms(&self) -> Option<u64> {
        if self.duration_ms == 0 || self.sample_rate == 0 {
            return None;
        }
        let elapsed_ms = self.decoded_src_frames.saturating_mul(1000) / self.sample_rate as u64;
        Some(self.duration_ms.saturating_sub(elapsed_ms))
    }

    /// Decodes the next packet and returns interleaved stereo `f32` samples resampled to `output_rate`.
    /// Returns `Ok(None)` at clean EOF.
    pub fn next_stereo_chunk(
        &mut self,
        output_rate: u32,
        speed: f32,
    ) -> Result<Option<Vec<f32>>, AudioError> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(pkt) => pkt,
                Err(SymphoniaError::IoError(ref err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let decoded = match self.decoder.decode(&packet) {
                Ok(d) => d,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(SymphoniaError::IoError(ref err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            };

            let spec = *decoded.spec();
            let frames = decoded.frames();
            if frames == 0 {
                continue;
            }
            self.decoded_src_frames = self.decoded_src_frames.saturating_add(frames as u64);

            let sbuf = self
                .sample_buf
                .get_or_insert_with(|| SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
            if sbuf.capacity() < frames * spec.channels.count() {
                *sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            }
            sbuf.copy_interleaved_ref(decoded);
            let samples = sbuf.samples();
            let ch = spec.channels.count().max(1);
            let src_rate = spec.rate.max(1);

            let mut stereo = Vec::with_capacity(frames * 2);
            for frame in samples.chunks_exact(ch) {
                let l = frame[0];
                let r = if ch > 1 { frame[1] } else { frame[0] };
                stereo.push(l);
                stereo.push(r);
            }

            let effective_speed = speed.clamp(0.45, 2.2) as f64;
            if src_rate == output_rate && (effective_speed - 1.0).abs() < 1e-4 {
                if let Some(last) = stereo.chunks_exact(2).last() {
                    self.prev_l = last[0];
                    self.prev_r = last[1];
                    self.has_prev = true;
                }
                return Ok(Some(stereo));
            }

            let resampled = self.resample_stereo(&stereo, src_rate, output_rate, effective_speed);
            return Ok(Some(resampled));
        }
    }

    fn resample_stereo(
        &mut self,
        input: &[f32],
        src_rate: u32,
        dst_rate: u32,
        speed: f64,
    ) -> Vec<f32> {
        let in_frames = input.len() / 2;
        if in_frames == 0 {
            return Vec::new();
        }
        let step = (src_rate as f64 * speed) / dst_rate as f64;
        let est_out = ((in_frames as f64 / step).ceil() as usize + 2) * 2;
        let mut out = Vec::with_capacity(est_out);

        while self.resample_phase < (in_frames as f64 - 1.0).max(0.0) {
            let idx = self.resample_phase.floor() as isize;
            let frac = (self.resample_phase - idx as f64) as f32;

            let (l0, r0) = if idx < 0 && self.has_prev {
                (self.prev_l, self.prev_r)
            } else {
                let i0 = (idx.max(0) as usize).min(in_frames - 1);
                (input[i0 * 2], input[i0 * 2 + 1])
            };
            let i1 = ((idx + 1).max(0) as usize).min(in_frames - 1);
            let (l1, r1) = (input[i1 * 2], input[i1 * 2 + 1]);

            out.push(l0 + (l1 - l0) * frac);
            out.push(r0 + (r1 - r0) * frac);
            self.resample_phase += step;
        }

        self.resample_phase -= in_frames as f64;
        self.prev_l = input[(in_frames - 1) * 2];
        self.prev_r = input[(in_frames - 1) * 2 + 1];
        self.has_prev = true;
        out
    }
}

/// Decodes a file in a single pass and extracts `bars` normalized RMS waveform peaks `[0.12, 1.0]`.
pub fn extract_waveform_peaks(path: &Path, bars: usize) -> Result<Vec<f32>, AudioError> {
    let bars = bars.max(16);
    let mut stream = OpenedStream::open(path)?;
    let mut raw_rms = Vec::with_capacity(1024);

    while let Some(chunk) = stream.next_stereo_chunk(stream.sample_rate, 1.0)? {
        if chunk.is_empty() {
            continue;
        }
        let mut sum_sq = 0.0f64;
        for s in &chunk {
            let v = *s as f64;
            sum_sq += v * v;
        }
        let rms = (sum_sq / chunk.len() as f64).sqrt() as f32;
        raw_rms.push(rms);
    }

    if raw_rms.is_empty() {
        return Ok(vec![0.18; bars]);
    }

    let mut peaks = Vec::with_capacity(bars);
    let total = raw_rms.len();
    let mut max_val = 0.001f32;

    for b in 0..bars {
        let start = (b * total) / bars;
        let end = (((b + 1) * total) / bars).max(start + 1).min(total);
        let mut bucket_peak = 0.0f32;
        for &val in &raw_rms[start..end] {
            if val > bucket_peak {
                bucket_peak = val;
            }
        }
        if bucket_peak > max_val {
            max_val = bucket_peak;
        }
        peaks.push(bucket_peak);
    }

    for p in &mut peaks {
        let norm = (*p / max_val).powf(0.75);
        *p = (0.12 + norm * 0.88).clamp(0.12, 1.0);
    }

    Ok(peaks)
}
