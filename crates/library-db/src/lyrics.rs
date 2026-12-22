use crate::LibraryError;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::id3::v2::{
    Frame, Id3v2Tag, SyncTextContentType, SynchronizedTextFrame, TimestampFormat,
};
use lofty::iff::aiff::AiffFile;
use lofty::iff::wav::WavFile;
use lofty::mpeg::MpegFile;
use lofty::prelude::Accessor;
use lofty::tag::{ItemKey, Tag};
use serde::Serialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_LYRICS_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_sec: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrackLyrics {
    pub synced: Vec<LyricLine>,
    pub unsynced: Option<String>,
    pub comment: Option<String>,
    pub source: String,
}

/// Returns true when the path has a `.lrc` extension (case-insensitive).
pub fn is_lyrics_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"))
}

/// Returns true when the path is an importable lyrics file (`.lrc` or `.txt`, case-insensitive).
pub fn is_importable_lyrics_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc") || ext.eq_ignore_ascii_case("txt"))
}

fn read_bounded_file(path: &Path, max_bytes: u64) -> Result<Vec<u8>, LibraryError> {
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(LibraryError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "lyrics file exceeds 2 MiB limit",
        )));
    }
    Ok(bytes)
}

fn ensure_not_symlink(path: &Path) -> Result<(), LibraryError> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(LibraryError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "refusing to write lyrics through a symlink",
            )));
        }
    }
    Ok(())
}

fn looks_like_binary(raw: &[u8]) -> bool {
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        return false;
    }
    raw.contains(&0)
}

/// Finds a sidecar lyrics file adjacent to `audio_path`, preferring `.lrc` (any case)
/// and falling back to an exact-stem `.txt` file (any case).
pub fn find_sidecar_lrc(audio_path: &Path) -> Option<PathBuf> {
    let direct = audio_path.with_extension("lrc");
    if direct.is_file() {
        return Some(direct);
    }

    let dir = audio_path.parent()?;
    let target_stem = audio_path.file_stem()?.to_string_lossy().to_ascii_lowercase();
    let entries = fs::read_dir(dir).ok()?;
    let mut txt_fallback: Option<PathBuf> = None;

    for entry in entries.filter_map(Result::ok) {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.to_ascii_lowercase() != target_stem {
            continue;
        }
        let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if ext.eq_ignore_ascii_case("lrc") {
            return Some(p);
        }
        if ext.eq_ignore_ascii_case("txt") && txt_fallback.is_none() {
            txt_fallback = Some(p);
        }
    }

    txt_fallback
}

/// Decodes raw lyrics bytes supporting UTF-8 (with or without BOM), UTF-16 LE/BE, and Windows-1252.
fn decode_lyrics_bytes(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        if let Ok(s) = std::str::from_utf8(rest) {
            return s.to_string();
        }
        return decode_windows_1252(rest);
    }

    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let iter = rest
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]));
        let decoded: String = char::decode_utf16(iter)
            .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect();
        return decoded.strip_prefix('\u{feff}').unwrap_or(&decoded).to_string();
    }

    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let iter = rest
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]));
        let decoded: String = char::decode_utf16(iter)
            .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect();
        return decoded.strip_prefix('\u{feff}').unwrap_or(&decoded).to_string();
    }

    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.strip_prefix('\u{feff}').unwrap_or(s).to_string();
    }

    decode_windows_1252(bytes)
}

fn decode_windows_1252(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = match b {
            0x80 => '\u{20AC}',
            0x82 => '\u{201A}',
            0x83 => '\u{0192}',
            0x84 => '\u{201E}',
            0x85 => '\u{2026}',
            0x86 => '\u{2020}',
            0x87 => '\u{2021}',
            0x88 => '\u{02C6}',
            0x89 => '\u{2030}',
            0x8A => '\u{0160}',
            0x8B => '\u{2039}',
            0x8C => '\u{0152}',
            0x8E => '\u{017D}',
            0x91 => '\u{2018}',
            0x92 => '\u{2019}',
            0x93 => '\u{201C}',
            0x94 => '\u{201D}',
            0x95 => '\u{2022}',
            0x96 => '\u{2013}',
            0x97 => '\u{2014}',
            0x98 => '\u{02DC}',
            0x99 => '\u{2122}',
            0x9A => '\u{0161}',
            0x9B => '\u{203A}',
            0x9C => '\u{0153}',
            0x9E => '\u{017E}',
            0x9F => '\u{0178}',
            other => other as char,
        };
        out.push(ch);
    }
    out
}

/// Validates and copies a lyrics file beside `audio_path` as UTF-8 `.lrc`, returning the loaded lyrics.
pub fn import_sidecar_lyrics(
    lyrics_src: &Path,
    audio_path: &Path,
) -> Result<TrackLyrics, LibraryError> {
    if !is_importable_lyrics_file(lyrics_src) {
        return Err(LibraryError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "lyrics file must have a .lrc or .txt extension",
        )));
    }
    if !lyrics_src.is_file() {
        return Err(LibraryError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("lyrics file not found: {}", lyrics_src.display()),
        )));
    }

    let raw = read_bounded_file(lyrics_src, MAX_LYRICS_BYTES)?;
    if looks_like_binary(&raw) {
        return Err(LibraryError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "lyrics file appears to be binary",
        )));
    }
    let decoded = decode_lyrics_bytes(&raw);
    if decoded.trim().is_empty() {
        return Err(LibraryError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "lyrics file is empty",
        )));
    }

    let dest = audio_path.with_extension("lrc");
    ensure_not_symlink(&dest)?;
    let same_file = matches!(
        (fs::canonicalize(lyrics_src), fs::canonicalize(&dest)),
        (Ok(a), Ok(b)) if a == b
    );
    let already_clean_utf8 = !raw.starts_with(&[0xEF, 0xBB, 0xBF])
        && std::str::from_utf8(&raw).is_ok();

    if !(same_file && already_clean_utf8) {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&dest, decoded.as_bytes())?;
    }

    Ok(load_track_lyrics(audio_path))
}

/// Writes UTF-8 lyrics text directly to the sidecar `.lrc` file beside `audio_path` and reloads it.
pub fn save_sidecar_lyrics_text(
    audio_path: &Path,
    content: &str,
) -> Result<TrackLyrics, LibraryError> {
    if content.trim().is_empty() {
        return Err(LibraryError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "lyrics content is empty",
        )));
    }
    if content.len() as u64 > MAX_LYRICS_BYTES {
        return Err(LibraryError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "lyrics content exceeds 2 MiB limit",
        )));
    }
    let dest = audio_path.with_extension("lrc");
    ensure_not_symlink(&dest)?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&dest, content.as_bytes())?;
    Ok(load_track_lyrics(audio_path))
}

/// Parses `.lrc` content (`[mm:ss.xx]`, `[mm:ss,xx]`, `[mm:ss:xx]`, `[hh:mm:ss.xx]`, multi-tag lines,
/// `[offset:+/-ms]`, and Enhanced LRC inline `<mm:ss.xx>` tags) into stably sorted lines.
pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    let mut offset_ms: f64 = 0.0;

    for raw in content.lines() {
        let mut rest = raw.strip_prefix('\u{feff}').unwrap_or(raw).trim();
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..end];
            if let Some(sec) = parse_lrc_timestamp(tag) {
                timestamps.push(sec);
                rest = rest[end + 1..].trim_start();
            } else if timestamps.is_empty() {
                if let Some((key, val)) = tag.split_once(':') {
                    if key.trim().eq_ignore_ascii_case("offset") {
                        if let Ok(ms) = val.trim().parse::<f64>() {
                            if ms.is_finite() {
                                offset_ms = ms;
                            }
                        }
                    }
                }
                rest = "";
                break;
            } else {
                // Preserve bracketed lyric text after a timestamp, e.g. [00:12.00][Chorus].
                break;
            }
        }
        if !timestamps.is_empty() {
            let text = strip_inline_lrc_timestamps(rest).trim().to_string();
            for time_sec in timestamps {
                lines.push(LyricLine {
                    time_sec,
                    text: text.clone(),
                });
            }
        }
    }

    if offset_ms != 0.0 {
        let shift_sec = offset_ms / 1000.0;
        for line in &mut lines {
            line.time_sec = (line.time_sec - shift_sec).max(0.0);
        }
    }

    lines.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    lines
}

fn strip_inline_lrc_timestamps(input: &str) -> String {
    if !input.contains('<') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 1..];
        if let Some(end) = after_open.find('>') {
            let inner = &after_open[..end];
            if parse_lrc_timestamp(inner).is_some() {
                rest = &after_open[end + 1..];
            } else {
                out.push('<');
                rest = after_open;
            }
        } else {
            out.push_str(&rest[start..]);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn parse_seconds_with_frac(sec_str: &str) -> Option<f64> {
    let normalized = sec_str.trim();
    if let Some((whole, frac)) = normalized
        .split_once('.')
        .or_else(|| normalized.split_once(','))
    {
        if !is_ascii_digits(whole) || !is_ascii_digits(frac) {
            return None;
        }
        let w: f64 = whole.parse().ok()?;
        let f: f64 = frac.parse().ok()?;
        let scale = 10f64.powi(frac.len() as i32);
        Some(w + f / scale)
    } else if is_ascii_digits(normalized) {
        normalized.parse::<f64>().ok()
    } else {
        None
    }
}

fn parse_lrc_timestamp(tag: &str) -> Option<f64> {
    let trimmed = tag.trim();
    let mut parts = trimmed.split(':');
    let p0 = parts.next()?.trim();
    let p1 = parts.next()?.trim();
    let p2 = parts.next().map(str::trim);
    if parts.next().is_some() {
        return None;
    }

    let total = match p2 {
        None => {
            if !is_ascii_digits(p0) {
                return None;
            }
            let mins: f64 = p0.parse().ok()?;
            let secs = parse_seconds_with_frac(p1)?;
            mins * 60.0 + secs
        }
        Some(third) => {
            if !is_ascii_digits(p0) || !is_ascii_digits(p1) {
                return None;
            }
            if third.contains('.') || third.contains(',') {
                let hours: f64 = p0.parse().ok()?;
                let mins: f64 = p1.parse().ok()?;
                let secs = parse_seconds_with_frac(third)?;
                hours * 3600.0 + mins * 60.0 + secs
            } else {
                if !is_ascii_digits(third) {
                    return None;
                }
                let mins: f64 = p0.parse().ok()?;
                let secs: f64 = p1.parse().ok()?;
                let frac: f64 = third.parse().ok()?;
                let scale = 10f64.powi(third.len() as i32);
                mins * 60.0 + secs + frac / scale
            }
        }
    };

    if total.is_finite() && total >= 0.0 {
        Some(total)
    } else {
        None
    }
}

fn is_lyrics_item_key(key: &ItemKey) -> bool {
    match key {
        ItemKey::Lyrics => true,
        ItemKey::Unknown(raw) => is_lyrics_field_name(raw),
        _ => false,
    }
}

fn is_lyrics_field_name(name: &str) -> bool {
    let normalized: String = name
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    matches!(
        normalized.as_str(),
        "lyrics" | "lyric" | "unsyncedlyrics" | "syncedlyrics"
    )
}

fn apply_embedded_lyrics_text(result: &mut TrackLyrics, text: &str) -> bool {
    let parsed = parse_lrc(text);
    if !parsed.is_empty() {
        result.synced = parsed;
        result.unsynced = None;
        result.source = "embedded.lrc".into();
        true
    } else {
        if result.unsynced.is_none() && !text.trim().is_empty() {
            result.unsynced = Some(text.to_string());
            result.source = "embedded.unsynced".into();
        }
        false
    }
}

fn extract_from_generic_tag(tag: &Tag, result: &mut TrackLyrics) -> bool {
    for item in tag.items() {
        if !is_lyrics_item_key(item.key()) {
            continue;
        }
        if let Some(text) = item.value().text() {
            if apply_embedded_lyrics_text(result, text) {
                return true;
            }
        }
    }
    false
}

fn parse_id3v2_lyrics_frames(id3v2: &Id3v2Tag, result: &mut TrackLyrics) {
    let mut sylt_lines = Vec::new();
    let mut user_texts = Vec::new();

    for frame in id3v2 {
        match frame {
            Frame::Binary(bin) if bin.id().as_str() == "SYLT" => {
                if let Ok(sylt) = SynchronizedTextFrame::parse(&bin.data, bin.flags()) {
                    if sylt.timestamp_format == TimestampFormat::MS
                        && matches!(
                            sylt.content_type,
                            SyncTextContentType::Lyrics | SyncTextContentType::Other
                        )
                    {
                        for (ms, text) in sylt.content {
                            sylt_lines.push(LyricLine {
                                time_sec: ms as f64 / 1000.0,
                                text: text.trim().to_string(),
                            });
                        }
                    }
                }
            }
            Frame::UserText(ut) if is_lyrics_field_name(&ut.description) => {
                user_texts.push(ut.content.as_str());
            }
            _ => {}
        }
    }

    if !sylt_lines.is_empty() {
        sylt_lines.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
        result.synced = sylt_lines;
        result.unsynced = None;
        result.source = "embedded.sylt".into();
        return;
    }

    for text in user_texts {
        if apply_embedded_lyrics_text(result, text) {
            return;
        }
    }
}

fn load_id3v2_raw_lyrics(audio_path: &Path, file_type: FileType, result: &mut TrackLyrics) {
    let Ok(mut file) = File::open(audio_path) else {
        return;
    };
    let opts = ParseOptions::new().read_properties(false);
    match file_type {
        FileType::Mpeg => {
            if let Ok(mpeg) = MpegFile::read_from(&mut file, opts) {
                if let Some(id3v2) = mpeg.id3v2() {
                    parse_id3v2_lyrics_frames(id3v2, result);
                }
            }
        }
        FileType::Wav => {
            if let Ok(wav) = WavFile::read_from(&mut file, opts) {
                if let Some(id3v2) = wav.id3v2() {
                    parse_id3v2_lyrics_frames(id3v2, result);
                }
            }
        }
        FileType::Aiff => {
            if let Ok(aiff) = AiffFile::read_from(&mut file, opts) {
                if let Some(id3v2) = aiff.id3v2() {
                    parse_id3v2_lyrics_frames(id3v2, result);
                }
            }
        }
        _ => {}
    }
}

/// Loads sidecar `.lrc`/`.txt` lyrics first, then falls back to embedded `lofty` lyrics and comments.
pub fn load_track_lyrics(audio_path: &Path) -> TrackLyrics {
    let mut result = TrackLyrics::default();

    if let Some(lrc_path) = find_sidecar_lrc(audio_path) {
        if let Ok(raw_bytes) = read_bounded_file(&lrc_path, MAX_LYRICS_BYTES) {
            let lrc_raw = decode_lyrics_bytes(&raw_bytes);
            let parsed = parse_lrc(&lrc_raw);
            if !parsed.is_empty() {
                result.synced = parsed;
                result.source = "sidecar.lrc".into();
            } else if !lrc_raw.trim().is_empty() {
                result.unsynced = Some(lrc_raw);
                result.source = "sidecar.txt".into();
            }
        }
    }

    if let Ok(tagged) = lofty::read_from_path(audio_path) {
        let primary = tagged.primary_tag();
        result.comment = primary
            .and_then(|t| t.comment().map(|c| c.into_owned()))
            .filter(|c| !c.trim().is_empty())
            .or_else(|| {
                tagged
                    .tags()
                    .iter()
                    .find_map(|t| t.comment().map(|c| c.into_owned()).filter(|c| !c.trim().is_empty()))
            });

        if result.synced.is_empty() {
            let mut found_synced = false;
            if let Some(tag) = primary {
                found_synced = extract_from_generic_tag(tag, &mut result);
            }
            if !found_synced {
                for tag in tagged.tags() {
                    if primary.is_some_and(|p| std::ptr::eq(p, tag)) {
                        continue;
                    }
                    if extract_from_generic_tag(tag, &mut result) {
                        found_synced = true;
                        break;
                    }
                }
            }
            if !found_synced && matches!(tagged.file_type(), FileType::Mpeg | FileType::Wav | FileType::Aiff) {
                load_id3v2_raw_lyrics(audio_path, tagged.file_type(), &mut result);
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::config::WriteOptions;
    use lofty::id3::v2::{BinaryFrame, FrameId};
    use lofty::prelude::TaggedFileExt;
    use lofty::tag::TagType;
    use lofty::TextEncoding;
    use std::borrow::Cow;
    use std::io::Write;

    fn write_minimal_wav(path: &Path) {
        let mut f = File::create(path).expect("create wav");
        let data = [0i16; 400];
        let data_bytes = (data.len() * 2) as u32;
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&44_100u32.to_le_bytes()).unwrap();
        f.write_all(&(44_100u32 * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();
        for s in data {
            f.write_all(&s.to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn parses_multi_timestamp_lrc_and_sorts() {
        let raw = "\
[ti:Test]
[00:12.50]Second chorus
[00:04.25][00:25.00]Repeated line
";
        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 3);
        assert!((lines[0].time_sec - 4.25).abs() < 1e-6);
        assert_eq!(lines[0].text, "Repeated line");
        assert!((lines[1].time_sec - 12.5).abs() < 1e-6);
        assert_eq!(lines[1].text, "Second chorus");
        assert!((lines[2].time_sec - 25.0).abs() < 1e-6);
        assert_eq!(lines[2].text, "Repeated line");
    }

    #[test]
    fn parses_extended_timestamps_offset_bom_enhanced_and_brackets() {
        let raw = "\u{feff}[offset:+500]\n\
[00:02:50][Chorus] Hello <00:02.75>world\n\
[00:05,250]Comma millis\n\
[01:02:03.40]Hour format\n";
        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 3);
        assert!((lines[0].time_sec - 2.0).abs() < 1e-6);
        assert_eq!(lines[0].text, "[Chorus] Hello world");
        assert!((lines[1].time_sec - 4.75).abs() < 1e-6);
        assert_eq!(lines[1].text, "Comma millis");
        assert!((lines[2].time_sec - 3722.9).abs() < 1e-6);
        assert_eq!(lines[2].text, "Hour format");
    }

    #[test]
    fn decodes_utf8_bom_utf16_and_windows_1252() {
        let utf8_bom = b"\xEF\xBB\xBF[00:01.00]Line one";
        assert_eq!(decode_lyrics_bytes(utf8_bom), "[00:01.00]Line one");

        let text = "[00:01.00]Caf\u{00e9}";
        let mut utf16le = vec![0xFF, 0xFE];
        for cu in text.encode_utf16() {
            utf16le.extend_from_slice(&cu.to_le_bytes());
        }
        assert_eq!(decode_lyrics_bytes(&utf16le), text);

        let mut utf16be = vec![0xFE, 0xFF];
        for cu in text.encode_utf16() {
            utf16be.extend_from_slice(&cu.to_be_bytes());
        }
        assert_eq!(decode_lyrics_bytes(&utf16be), text);

        let cp1252 = b"[00:01.00]It\x92s fine\x85";
        assert_eq!(decode_lyrics_bytes(cp1252), "[00:01.00]It\u{2019}s fine\u{2026}");
    }

    #[test]
    fn imports_utf16_sidecar_and_finds_case_insensitive_lrc() {
        let dir = std::env::temp_dir().join("plinth_lyrics_import_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let wav = dir.join("Track One.wav");
        write_minimal_wav(&wav);

        let upper_lrc = dir.join("track one.LRC");
        fs::write(&upper_lrc, "[00:01.00]Found uppercase\n").unwrap();
        let found = find_sidecar_lrc(&wav).expect("find uppercase lrc");
        assert_eq!(
            found.file_name().unwrap().to_string_lossy().to_ascii_lowercase(),
            "track one.lrc"
        );

        let src_dir = dir.join("downloads");
        fs::create_dir_all(&src_dir).unwrap();
        let src_lrc = src_dir.join("external.lrc");
        let mut utf16le = vec![0xFF, 0xFE];
        for cu in "[00:03.50]Imported line".encode_utf16() {
            utf16le.extend_from_slice(&cu.to_le_bytes());
        }
        fs::write(&src_lrc, utf16le).unwrap();

        let loaded = import_sidecar_lyrics(&src_lrc, &wav).expect("import sidecar");
        assert_eq!(loaded.source, "sidecar.lrc");
        assert_eq!(loaded.synced.len(), 1);
        assert!((loaded.synced[0].time_sec - 3.5).abs() < 1e-6);
        assert_eq!(loaded.synced[0].text, "Imported line");

        let written = fs::read_to_string(wav.with_extension("lrc")).expect("utf8 output");
        assert_eq!(written, "[00:03.50]Imported line");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn loads_embedded_id3v2_sylt_and_custom_lyrics_tag() {
        let dir = std::env::temp_dir().join("plinth_lyrics_sylt_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("sylt.wav");
        write_minimal_wav(&wav);

        let sylt = SynchronizedTextFrame::new(
            TextEncoding::UTF8,
            *b"eng",
            TimestampFormat::MS,
            SyncTextContentType::Lyrics,
            None,
            vec![
                (1500, "First synced line".into()),
                (4200, "Second synced line".into()),
            ],
        );
        let sylt_bytes = sylt.as_bytes().expect("encode sylt");
        let mut id3v2 = Id3v2Tag::new();
        id3v2.insert(Frame::Binary(BinaryFrame::new(
            FrameId::Valid(Cow::Borrowed("SYLT")),
            sylt_bytes,
        )));

        let mut tagged = lofty::read_from_path(&wav).expect("read wav");
        tagged.insert_tag(id3v2.into());
        tagged.save_to_path(&wav, WriteOptions::default()).expect("save id3v2");

        let loaded = load_track_lyrics(&wav);
        assert_eq!(loaded.source, "embedded.sylt");
        assert_eq!(loaded.synced.len(), 2);
        assert!((loaded.synced[0].time_sec - 1.5).abs() < 1e-6);
        assert_eq!(loaded.synced[0].text, "First synced line");
        assert!((loaded.synced[1].time_sec - 4.2).abs() < 1e-6);
        assert_eq!(loaded.synced[1].text, "Second synced line");

        // Also verify custom UNSYNCEDLYRICS item fallback via generic Tag (as produced from Vorbis/APE)
        let mut custom = Tag::new(TagType::VorbisComments);
        custom.insert_unchecked(lofty::tag::TagItem::new(
            ItemKey::Unknown("UNSYNCEDLYRICS".into()),
            lofty::tag::ItemValue::Text("Plain verse".into()),
        ));
        let mut res = TrackLyrics::default();
        assert!(!extract_from_generic_tag(&custom, &mut res));
        assert_eq!(res.source, "embedded.unsynced");
        assert_eq!(res.unsynced.as_deref(), Some("Plain verse"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_invalid_extension_binary_and_oversized_lyrics() {
        let dir = std::env::temp_dir().join("plinth_lyrics_security_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("song.wav");
        write_minimal_wav(&wav);

        let wrong_ext = dir.join("secret.env");
        fs::write(&wrong_ext, "KEY=VALUE").unwrap();
        assert!(import_sidecar_lyrics(&wrong_ext, &wav).is_err());

        let binary_lrc = dir.join("bin.lrc");
        fs::write(&binary_lrc, b"[00:01.00]abc\0def").unwrap();
        assert!(import_sidecar_lyrics(&binary_lrc, &wav).is_err());

        let big_lrc = dir.join("big.lrc");
        fs::write(&big_lrc, vec![b'a'; MAX_LYRICS_BYTES as usize + 16]).unwrap();
        assert!(import_sidecar_lyrics(&big_lrc, &wav).is_err());

        // Oversized sidecar beside the audio file is safely ignored by load_track_lyrics.
        fs::write(wav.with_extension("lrc"), vec![b'a'; MAX_LYRICS_BYTES as usize + 16]).unwrap();
        let loaded = load_track_lyrics(&wav);
        assert!(loaded.synced.is_empty());
        assert!(loaded.unsynced.is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
