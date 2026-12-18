use crate::TrackMeta;
use image::imageops::FilterType;
use lofty::file::FileType;
use lofty::picture::PictureType;
use lofty::prelude::{Accessor, AudioFile, TaggedFileExt};
use lofty::tag::ItemKey;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "flac", "wav", "alac", "m4a", "aac", "mp3", "ogg", "oga", "opus", "aiff", "aif",
];

const FOLDER_COVER_NAMES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "cover.webp",
    "folder.jpg",
    "folder.png",
    "front.jpg",
    "front.png",
];

#[derive(Debug, Clone)]
pub struct ScannedCover {
    pub hash: String,
    pub mime: String,
    pub data: Vec<u8>,
    pub tint_hex: String,
}

#[derive(Debug, Clone)]
pub struct ScannedTrack {
    pub meta: TrackMeta,
    pub mtime_secs: i64,
    pub file_size: i64,
    pub cover: Option<ScannedCover>,
}

/// Walks all provided folders in parallel, parsing tags and cover art via `lofty`.
pub fn scan_folders<F>(folders: &[String], on_progress: F) -> Vec<ScannedTrack>
where
    F: Fn(usize, usize) + Sync + Send,
{
    let mut files = Vec::new();
    for root in folders {
        for entry in WalkDir::new(root)
            .follow_links(true)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            if is_supported_audio(entry.path()) {
                files.push(entry.into_path());
            }
        }
    }

    let total = files.len();
    on_progress(0, total);
    let counter = std::sync::atomic::AtomicUsize::new(0);

    let results: Vec<ScannedTrack> = files
        .par_iter()
        .filter_map(|path| {
            let parsed = parse_audio_file(path);
            let done = counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if done == total || done % 16 == 0 {
                on_progress(done, total);
            }
            parsed
        })
        .collect();

    results
}

pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn parse_audio_file(path: &Path) -> Option<ScannedTrack> {
    let meta_fs = fs::metadata(path).ok()?;
    let mtime_secs = meta_fs
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let file_size = meta_fs.len() as i64;
    let added_at_unix = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let canonical_str = path.to_string_lossy().to_string();
    let id = blake3::hash(canonical_str.as_bytes()).to_hex()[..24].to_string();
    let folder = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string();

    let tagged = lofty::read_from_path(path).ok();

    let (
        title,
        artist,
        album,
        album_artist,
        track_number,
        disc_number,
        year,
        genre,
        composer,
        bpm,
        rg_track,
        rg_album,
        cover,
        duration_ms,
        codec,
        sample_rate_hz,
        bit_depth,
        bitrate_kbps,
        lossless,
    ) = if let Some(ref tf) = tagged {
        let props = tf.properties();
        let (codec_name, is_lossless) = classify_codec(tf.file_type(), path);
        let duration = props.duration().as_millis() as u64;
        let sr = props.sample_rate().unwrap_or(44_100);
        let bd = props.bit_depth();
        let br = props
            .audio_bitrate()
            .or_else(|| props.overall_bitrate())
            .unwrap_or(0);

        let tag = tf.primary_tag().or_else(|| tf.first_tag());
        let title = tag
            .and_then(|t| t.title().map(|s| s.into_owned()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| fallback_title.clone());
        let artist = tag
            .and_then(|t| t.artist().map(|s| s.into_owned()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Unknown Artist".to_string());
        let album = tag
            .and_then(|t| t.album().map(|s| s.into_owned()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Unknown Album".to_string());
        let album_artist = tag
            .and_then(|t| t.get_string(&ItemKey::AlbumArtist).map(str::to_string));
        let track_number = tag.and_then(|t| t.track());
        let disc_number = tag.and_then(|t| t.disk());
        let year = tag.and_then(|t| t.year()).map(|y| y as u16);
        let genre = tag.and_then(|t| t.genre().map(|s| s.into_owned()));
        let composer = tag.and_then(|t| t.get_string(&ItemKey::Composer).map(str::to_string));
        let bpm = tag
            .and_then(|t| t.get_string(&ItemKey::Bpm))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .map(|v| v.round() as u16);
        let rg_track = tag
            .and_then(|t| t.get_string(&ItemKey::ReplayGainTrackGain))
            .and_then(parse_db_value);
        let rg_album = tag
            .and_then(|t| t.get_string(&ItemKey::ReplayGainAlbumGain))
            .and_then(parse_db_value);

        let embedded_cover = tag.and_then(|t| {
            let pics = t.pictures();
            let chosen = pics
                .iter()
                .find(|p| p.pic_type() == PictureType::CoverFront)
                .or_else(|| pics.first())?;
            let mime = chosen
                .mime_type()
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| "image/jpeg".to_string());
            Some(build_scanned_cover(chosen.data().to_vec(), mime))
        });

        let cover = embedded_cover.or_else(|| load_folder_cover(path));

        (
            title,
            artist,
            album,
            album_artist,
            track_number,
            disc_number,
            year,
            genre,
            composer,
            bpm,
            rg_track,
            rg_album,
            cover,
            duration,
            codec_name,
            sr,
            bd,
            br,
            is_lossless,
        )
    } else {
        let (codec_name, is_lossless) = classify_ext(path);
        (
            fallback_title,
            "Unknown Artist".to_string(),
            "Unknown Album".to_string(),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            load_folder_cover(path),
            0,
            codec_name,
            44_100,
            None,
            0,
            is_lossless,
        )
    };

    let cover_hash = cover.as_ref().map(|c| c.hash.clone());
    let sleeve_tint = cover.as_ref().map(|c| c.tint_hex.clone());

    Some(ScannedTrack {
        meta: TrackMeta {
            id,
            path: canonical_str,
            folder,
            title,
            artist,
            album,
            album_artist,
            track_number,
            disc_number,
            year,
            genre,
            composer,
            duration_ms,
            codec,
            sample_rate_hz,
            bit_depth,
            bitrate_kbps,
            lossless,
            bpm,
            replay_gain_track_db: rg_track,
            replay_gain_album_db: rg_album,
            cover_hash,
            sleeve_tint,
            added_at_unix,
        },
        mtime_secs,
        file_size,
        cover,
    })
}

fn load_folder_cover(audio_path: &Path) -> Option<ScannedCover> {
    let dir = audio_path.parent()?;
    let entries: HashMap<String, PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().map(|ft| ft.is_file()).unwrap_or(false))
        .map(|e| (e.file_name().to_string_lossy().to_ascii_lowercase(), e.path()))
        .collect();

    for name in FOLDER_COVER_NAMES {
        if let Some(cover_path) = entries.get(*name) {
            if let Ok(bytes) = fs::read(cover_path) {
                let mime = if name.ends_with("png") {
                    "image/png"
                } else if name.ends_with("webp") {
                    "image/webp"
                } else {
                    "image/jpeg"
                };
                return Some(build_scanned_cover(bytes, mime.to_string()));
            }
        }
    }
    None
}

pub fn build_scanned_cover(data: Vec<u8>, mime: String) -> ScannedCover {
    let hash = blake3::hash(&data).to_hex()[..24].to_string();
    let tint_hex = compute_muted_tint_hex(&data).unwrap_or_else(|| "#7E7262".to_string());
    ScannedCover {
        hash,
        mime,
        data,
        tint_hex,
    }
}

/// Extracts a muted, desaturated editorial wash hex (`#RRGGBB`) from cover bytes.
pub fn compute_muted_tint_hex(image_bytes: &[u8]) -> Option<String> {
    let img = image::load_from_memory(image_bytes).ok()?;
    let thumb = img.resize(16, 16, FilterType::Triangle).to_rgb8();

    let (mut sum_r, mut sum_g, mut sum_b, mut count) = (0f32, 0f32, 0f32, 0f32);
    for px in thumb.pixels() {
        let [r, g, b] = px.0;
        let luma = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0;
        // Skip near-white/near-black borders to avoid washing out the tint.
        let weight = if luma > 0.08 && luma < 0.92 { 1.0 } else { 0.25 };
        sum_r += r as f32 * weight;
        sum_g += g as f32 * weight;
        sum_b += b as f32 * weight;
        count += weight;
    }
    if count <= 0.0 {
        return None;
    }

    let r = (sum_r / count) / 255.0;
    let g = (sum_g / count) / 255.0;
    let b = (sum_b / count) / 255.0;

    let (h, s, l) = rgb_to_hsl(r, g, b);
    let muted_s = s.min(0.20);
    let balanced_l = l.clamp(0.40, 0.56);
    let (mr, mg, mb) = hsl_to_rgb(h, muted_s, balanced_l);

    Some(format!(
        "#{:02X}{:02X}{:02X}",
        (mr * 255.0).round() as u8,
        (mg * 255.0).round() as u8,
        (mb * 255.0).round() as u8
    ))
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-5 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - r).abs() < 1e-5 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-5 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s < 1e-5 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue_to_rgb = |t_in: f32| {
        let mut t = t_in;
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            return p + (q - p) * 6.0 * t;
        }
        if t < 0.5 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
        }
        p
    };
    (
        hue_to_rgb(h + 1.0 / 3.0),
        hue_to_rgb(h),
        hue_to_rgb(h - 1.0 / 3.0),
    )
}

fn parse_db_value(raw: &str) -> Option<f32> {
    let cleaned = raw
        .split_whitespace()
        .next()?
        .trim_end_matches(|c: char| c.is_ascii_alphabetic());
    cleaned.parse::<f32>().ok()
}

fn classify_codec(ft: FileType, path: &Path) -> (String, bool) {
    match ft {
        FileType::Flac => ("FLAC".into(), true),
        FileType::Wav => ("WAV".into(), true),
        FileType::Aiff => ("AIFF".into(), true),
        FileType::Opus => ("OPUS".into(), false),
        FileType::Vorbis => ("OGG".into(), false),
        FileType::Mpeg => ("MP3".into(), false),
        FileType::Aac => ("AAC".into(), false),
        FileType::Mp4 => {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "alac" {
                ("ALAC".into(), true)
            } else {
                ("M4A".into(), false)
            }
        }
        _ => classify_ext(path),
    }
}

fn classify_ext(path: &Path) -> (String, bool) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("AUDIO")
        .to_ascii_uppercase();
    let lossless = matches!(ext.as_str(), "FLAC" | "WAV" | "ALAC" | "AIFF" | "AIF");
    (ext, lossless)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};
    use std::io::Cursor;

    #[test]
    fn muted_tint_clamps_saturation_for_editorial_backdrop() {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(32, 32, Rgb([255, 20, 10]));
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .expect("encode test png");

        let hex = compute_muted_tint_hex(&png_bytes).expect("compute tint");
        assert!(hex.starts_with('#') && hex.len() == 7);
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap() as f32 / 255.0;
        let g = u8::from_str_radix(&hex[3..5], 16).unwrap() as f32 / 255.0;
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap() as f32 / 255.0;
        let (_, s, l) = rgb_to_hsl(r, g, b);
        assert!(s <= 0.22, "expected desaturated tint, got s={s}");
        assert!((0.38..=0.58).contains(&l), "expected balanced lightness, got l={l}");
    }
}
