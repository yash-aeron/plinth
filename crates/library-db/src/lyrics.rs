use lofty::prelude::{Accessor, TaggedFileExt};
use lofty::tag::ItemKey;
use serde::Serialize;
use std::fs;
use std::path::Path;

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

/// Parses standard `.lrc` content (`[mm:ss.xx]` or `[mm:ss.xxx]`, multi-tag lines) into sorted lines.
pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in content.lines() {
        let mut rest = raw.trim();
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..end];
            if let Some(sec) = parse_lrc_timestamp(tag) {
                timestamps.push(sec);
                rest = rest[end + 1..].trim_start();
            } else {
                // Metadata tag like [ar:...], [ti:...], [offset:...]
                rest = rest[end + 1..].trim_start();
                if timestamps.is_empty() {
                    rest = "";
                    break;
                }
            }
        }
        if !timestamps.is_empty() {
            let text = rest.trim().to_string();
            for time_sec in timestamps {
                lines.push(LyricLine {
                    time_sec,
                    text: text.clone(),
                });
            }
        }
    }
    lines.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<f64> {
    let (min_str, sec_str) = tag.split_once(':')?;
    let mins: f64 = min_str.trim().parse().ok()?;
    let secs: f64 = sec_str.trim().parse().ok()?;
    if mins.is_finite() && secs.is_finite() && mins >= 0.0 && secs >= 0.0 {
        Some(mins * 60.0 + secs)
    } else {
        None
    }
}

/// Loads sidecar `.lrc` lyrics first, then falls back to embedded `lofty` lyrics and comments.
pub fn load_track_lyrics(audio_path: &Path) -> TrackLyrics {
    let lrc_path = audio_path.with_extension("lrc");
    let mut result = TrackLyrics::default();

    if let Ok(lrc_raw) = fs::read_to_string(&lrc_path) {
        let parsed = parse_lrc(&lrc_raw);
        if !parsed.is_empty() {
            result.synced = parsed;
            result.source = "sidecar.lrc".into();
        } else if !lrc_raw.trim().is_empty() {
            result.unsynced = Some(lrc_raw);
            result.source = "sidecar.txt".into();
        }
    }

    if let Ok(tagged) = lofty::read_from_path(audio_path) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            result.comment = tag
                .comment()
                .map(|c| c.into_owned())
                .filter(|c| !c.trim().is_empty());

            if result.synced.is_empty() && result.unsynced.is_none() {
                if let Some(embedded) = tag.get_string(&ItemKey::Lyrics) {
                    let parsed = parse_lrc(embedded);
                    if !parsed.is_empty() {
                        result.synced = parsed;
                        result.source = "embedded.lrc".into();
                    } else if !embedded.trim().is_empty() {
                        result.unsynced = Some(embedded.to_string());
                        result.source = "embedded.unsynced".into();
                    }
                }
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
