use crate::tagger::{write_track_tags, TrackTagUpdate};
use crate::LibraryError;
use image::{ImageBuffer, Rgb};
use std::f32::consts::TAU;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

const DEMO_WAV_NAME: &str = "01 - Warm Plinth Study.wav";
const DEMO_LRC_NAME: &str = "01 - Warm Plinth Study.lrc";

/// Synthesizes a 24-second stereo ambient electric-piano WAV study, embeds editorial cover art
/// and full tags via `lofty`, and writes a matching synced `.lrc` sidecar file.
pub fn ensure_demo_track(dir: &Path) -> Result<PathBuf, LibraryError> {
    fs::create_dir_all(dir)?;
    let wav_path = dir.join(DEMO_WAV_NAME);
    let lrc_path = dir.join(DEMO_LRC_NAME);

    if !wav_path.exists() {
        write_ambient_piano_wav(&wav_path)?;
        let cover_path = dir.join("_plinth_demo_cover.png");
        write_demo_cover_png(&cover_path)?;

        let patch = TrackTagUpdate {
            title: "Warm Plinth Study".into(),
            artist: "Studio Ensemble".into(),
            album: "Braun Session Vol. I".into(),
            album_artist: Some("Studio Ensemble".into()),
            track_number: Some(1),
            disc_number: Some(1),
            year: Some(2026),
            genre: Some("Ambient Jazz".into()),
            composer: Some("Plinth Reference Audio".into()),
            bpm: Some(76),
            comment: Some(
                "44.1 kHz stereo reference study generated locally by Plinth for playback, EQ, VU metering, and synced lyrics verification."
                    .into(),
            ),
            cover_image_path: Some(cover_path.to_string_lossy().to_string()),
        };
        let _ = write_track_tags(&wav_path, &patch)?;
        let _ = fs::remove_file(&cover_path);
    }

    if !lrc_path.exists() {
        let lrc = "\
[ti:Warm Plinth Study]
[ar:Studio Ensemble]
[al:Braun Session Vol. I]
[00:00.00]I. Fmaj7 — Warm electric piano opens the stereo field
[00:06.00]II. Em7 — Soft overtones settle across the matte hall
[00:12.00]III. Dm9 — Ninth extension breathes in gentle detune
[00:18.00]IV. Cmaj7 — Final cadence decays toward silence
";
        fs::write(&lrc_path, lrc)?;
    }

    Ok(wav_path)
}

fn write_ambient_piano_wav(path: &Path) -> Result<(), LibraryError> {
    let sr = 44_100u32;
    let chord_secs = 6u32;
    // Fmaj7 -> Em7 -> Dm9 -> Cmaj7
    let chords: [[f32; 4]; 4] = [
        [174.61, 220.00, 261.63, 329.63],
        [164.81, 196.00, 246.94, 293.66],
        [146.83, 174.61, 220.00, 329.63],
        [130.81, 164.81, 196.00, 246.94],
    ];
    let total_frames = sr * chord_secs * chords.len() as u32;
    let data_bytes = total_frames * 4;

    let mut f = File::create(path)?;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&sr.to_le_bytes())?;
    f.write_all(&(sr * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_bytes.to_le_bytes())?;

    let frames_per_chord = sr * chord_secs;
    let mut buf = Vec::with_capacity(4096 * 4);

    for n in 0..total_frames {
        let chord_idx = ((n / frames_per_chord) as usize).min(chords.len() - 1);
        let local_n = n % frames_per_chord;
        let t_chord = local_n as f32 / sr as f32;
        let t_total = n as f32 / sr as f32;

        let attack = (t_chord / 0.18).min(1.0);
        let release = ((chord_secs as f32 - t_chord) / 0.65).min(1.0);
        let env = attack * release * (-t_chord * 0.24).exp();

        let mut l = 0.0f32;
        let mut r = 0.0f32;
        for (voice_i, &freq) in chords[chord_idx].iter().enumerate() {
            let detune = 1.0 + (voice_i as f32 - 1.5) * 0.0012;
            let ph_l = TAU * freq * t_total;
            let ph_r = TAU * freq * detune * t_total;
            let tone_l = ph_l.sin() + 0.28 * (2.0 * ph_l).sin() + 0.09 * (3.0 * ph_l).sin();
            let tone_r = ph_r.sin() + 0.28 * (2.0 * ph_r).sin() + 0.09 * (3.0 * ph_r).sin();
            let pan = 0.35 + (voice_i as f32) * 0.1;
            l += tone_l * (1.0 - pan * 0.35);
            r += tone_r * (0.65 + pan * 0.35);
        }

        let sl = ((l * env * 0.16).clamp(-0.95, 0.95) * i16::MAX as f32) as i16;
        let sr_samp = ((r * env * 0.16).clamp(-0.95, 0.95) * i16::MAX as f32) as i16;
        buf.extend_from_slice(&sl.to_le_bytes());
        buf.extend_from_slice(&sr_samp.to_le_bytes());
        if buf.len() >= 16_384 {
            f.write_all(&buf)?;
            buf.clear();
        }
    }
    if !buf.is_empty() {
        f.write_all(&buf)?;
    }
    Ok(())
}

fn write_demo_cover_png(path: &Path) -> Result<(), LibraryError> {
    let size = 256u32;
    let img = ImageBuffer::from_fn(size, size, |x, y| {
        let fx = x as f32;
        let fy = y as f32;
        let dist_center = ((fx - 128.0).powi(2) + (fy - 122.0).powi(2)).sqrt();
        let dist_stylus = ((fx - 166.0).powi(2) + (fy - 86.0).powi(2)).sqrt();
        if dist_stylus <= 16.0 {
            Rgb([217u8, 78, 40]) // Braun orange
        } else if (dist_center - 74.0).abs() <= 4.0 || (dist_center - 44.0).abs() <= 2.0 {
            Rgb([244u8, 241, 234]) // Warm paper ring
        } else if x >= 44 && x <= 212 && y >= 42 && y <= 206 {
            Rgb([42u8, 38, 34]) // Inner monolith sleeve
        } else {
            Rgb([21u8, 20, 18]) // Warm espresso matte
        }
    });
    img.save(path)
        .map_err(|e| LibraryError::Io(std::io::Error::other(e.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{load_track_lyrics, scan_folders, LibraryDb};

    #[test]
    fn generates_demo_track_with_tags_cover_and_synced_lyrics() {
        let dir = std::env::temp_dir().join("plinth_demo_unit_test");
        let _ = fs::remove_dir_all(&dir);
        let wav = ensure_demo_track(&dir).expect("create demo track");
        assert!(wav.exists());

        let folder_str = dir.to_string_lossy().to_string();
        let scanned = scan_folders(std::slice::from_ref(&folder_str), |_, _| {});
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].meta.title, "Warm Plinth Study");
        assert_eq!(scanned[0].meta.artist, "Studio Ensemble");
        assert!(scanned[0].meta.cover_hash.is_some());

        let mut db = LibraryDb::open_in_memory().unwrap();
        db.add_folder(&folder_str).unwrap();
        db.upsert_scanned_batch(&scanned, &[folder_str]).unwrap();
        let cov_hash = scanned[0].meta.cover_hash.as_ref().unwrap();
        let cov_url = db.get_cover_data_url(cov_hash).unwrap().unwrap();
        assert!(cov_url.starts_with("data:image/png;base64,"));

        let lyrics = load_track_lyrics(&wav);
        assert_eq!(lyrics.synced.len(), 4);
        assert_eq!(lyrics.source, "sidecar.lrc");

        let _ = fs::remove_dir_all(&dir);
    }
}
