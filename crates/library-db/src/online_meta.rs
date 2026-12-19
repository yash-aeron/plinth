use crate::scanner::{build_scanned_cover, ScannedTrack};
use crate::tagger::{write_track_tags_with_cover, TrackTagUpdate};
use crate::{LibraryError, TrackMeta};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

const USER_AGENT: &str = "Plinth/0.1.0 (local-hifi-player)";
const MAX_COVER_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineMetadataMatch {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub artwork_url: Option<String>,
    pub source: String,
}

/// Normalizes a messy local filename / partial tag pair into a clean search query.
pub fn clean_query_from_track(title: &str, artist: &str) -> String {
    let normalized = title.replace('_', " ");
    let mut s = normalized.trim().to_string();

    // Strip leading track numbers such as "01 - ", "01. ", "1 - ", or "01 ".
    let trimmed_digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !trimmed_digits.is_empty() && trimmed_digits.len() <= 3 {
        let rest = s[trimmed_digits.len()..].trim_start();
        if let Some(after_sep) = rest
            .strip_prefix('-')
            .or_else(|| rest.strip_prefix('.'))
            .or_else(|| rest.strip_prefix('_'))
        {
            s = after_sep.trim_start().to_string();
        } else if s[trimmed_digits.len()..].starts_with(' ') && !rest.is_empty() {
            s = rest.to_string();
        }
    }

    // Remove common download/rip tags in (...) or [...].
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(start) = rest.find(open) {
            out.push_str(&rest[..start]);
            let after_open = &rest[start + 1..];
            if let Some(end) = after_open.find(close) {
                let inner = after_open[..end].trim();
                if !is_noise_bracket(inner) {
                    out.push(open);
                    out.push_str(inner);
                    out.push(close);
                }
                rest = &after_open[end + 1..];
            } else {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
        out.push_str(rest);
        s = out;
    }

    let cleaned_title = collapse_spaces(&s);
    let artist_clean = collapse_spaces(artist);
    let ignore_artist = artist_clean.is_empty()
        || artist_clean.eq_ignore_ascii_case("Unknown Artist")
        || cleaned_title
            .to_ascii_lowercase()
            .contains(&artist_clean.to_ascii_lowercase());

    if ignore_artist {
        cleaned_title
    } else if cleaned_title.is_empty() {
        artist_clean
    } else {
        format!("{artist_clean} {cleaned_title}")
    }
}

fn is_noise_bracket(inner: &str) -> bool {
    let lower = inner.to_ascii_lowercase();
    const NOISE: &[&str] = &[
        "official audio",
        "official video",
        "official music video",
        "lyric video",
        "lyrics",
        "audio",
        "hd",
        "hq",
        "320kbps",
        "flac",
        "mp3",
        "visualizer",
    ];
    NOISE.iter().any(|n| lower == *n || lower.contains(n))
}

fn collapse_spaces(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Returns true when a track is missing cover art or essential artist/album metadata.
pub fn needs_online_enrichment(meta: &TrackMeta) -> bool {
    meta.cover_hash.is_none()
        || meta.artist.eq_ignore_ascii_case("Unknown Artist")
        || meta.album.eq_ignore_ascii_case("Unknown Album")
}

/// Searches public music catalogs (iTunes primary, MusicBrainz fallback) for metadata and artwork.
pub fn search_online_metadata(query: &str) -> Result<Vec<OnlineMetadataMatch>, LibraryError> {
    let clean = collapse_spaces(query);
    if clean.is_empty() {
        return Ok(Vec::new());
    }

    let client = http_client()?;
    let encoded = percent_encode_query(&clean);

    let itunes_url = format!("https://itunes.apple.com/search?term={encoded}&entity=song&limit=6");
    if let Ok(resp) = client.get(&itunes_url).send() {
        if resp.status().is_success() {
            if let Ok(text) = resp.text() {
                if let Ok(matches) = parse_itunes_search_json(&text) {
                    if !matches.is_empty() {
                        return Ok(matches);
                    }
                }
            }
        }
    }

    let mb_url = format!(
        "https://musicbrainz.org/ws/2/recording/?query={encoded}&fmt=json&limit=5"
    );
    match client.get(&mb_url).send() {
        Ok(resp) if resp.status().is_success() => {
            let text = resp
                .text()
                .map_err(|e| LibraryError::Io(std::io::Error::other(e.to_string())))?;
            parse_musicbrainz_json(&text)
        }
        Ok(resp) => Err(LibraryError::Io(std::io::Error::other(format!(
            "online lookup returned HTTP {}",
            resp.status()
        )))),
        Err(e) => Err(LibraryError::Io(std::io::Error::other(e.to_string()))),
    }
}

/// Ensures cover artwork fetches only target known trusted HTTPS artwork CDNs.
pub fn is_trusted_artwork_url(raw: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let Some(host) = url.host() else {
        return false;
    };
    let domain = host.to_string().to_ascii_lowercase();
    let clean = domain.trim_end_matches('.');
    if clean.parse::<std::net::IpAddr>().is_ok() || clean == "localhost" {
        return false;
    }
    matches!(clean, "mzstatic.com" | "coverartarchive.org" | "archive.org")
        || clean.ends_with(".mzstatic.com")
        || clean.ends_with(".archive.org")
}

/// Downloads cover artwork bytes and determines its MIME type.
pub fn download_artwork(url: &str) -> Option<(Vec<u8>, String)> {
    if !is_trusted_artwork_url(url) {
        return None;
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 3 || !is_trusted_artwork_url(attempt.url().as_str()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .ok()?;
    let resp = client.get(url).send().ok()?;
    if !resp.status().is_success() || !is_trusted_artwork_url(resp.url().as_str()) {
        return None;
    }
    let header_mime = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_ascii_lowercase);
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(resp, MAX_COVER_BYTES as u64 + 1), &mut bytes).ok()?;
    if bytes.is_empty() || bytes.len() > MAX_COVER_BYTES {
        return None;
    }

    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || header_mime.as_deref().is_some_and(|m| m.contains("png"))
    {
        "image/png".to_string()
    } else if (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
        || header_mime.as_deref().is_some_and(|m| m.contains("webp"))
    {
        "image/webp".to_string()
    } else {
        "image/jpeg".to_string()
    };

    Some((bytes.to_vec(), mime))
}

/// Applies an online metadata match to a scanned track, embedding artwork + tags via `lofty`
/// with an in-memory/SQLite fallback if the underlying audio container resists tag writing.
pub fn enrich_scanned_track(
    scanned: &ScannedTrack,
    candidate: &OnlineMetadataMatch,
) -> ScannedTrack {
    let cover_dl = candidate
        .artwork_url
        .as_deref()
        .and_then(download_artwork);

    let patch = TrackTagUpdate {
        title: if candidate.title.trim().is_empty() {
            scanned.meta.title.clone()
        } else {
            candidate.title.clone()
        },
        artist: if candidate.artist.trim().is_empty() {
            scanned.meta.artist.clone()
        } else {
            candidate.artist.clone()
        },
        album: if candidate.album.trim().is_empty() {
            scanned.meta.album.clone()
        } else {
            candidate.album.clone()
        },
        album_artist: candidate
            .album_artist
            .clone()
            .or_else(|| Some(candidate.artist.clone())),
        track_number: candidate.track_number.or(scanned.meta.track_number),
        disc_number: candidate.disc_number.or(scanned.meta.disc_number),
        year: candidate.year.or(scanned.meta.year),
        genre: candidate.genre.clone().or_else(|| scanned.meta.genre.clone()),
        composer: scanned.meta.composer.clone(),
        bpm: scanned.meta.bpm,
        comment: crate::lyrics::load_track_lyrics(Path::new(&scanned.meta.path)).comment,
        cover_image_path: None,
    };

    let cover_ref = cover_dl
        .as_ref()
        .map(|(bytes, mime)| (bytes.as_slice(), mime.as_str()));

    if let Ok(updated) = write_track_tags_with_cover(Path::new(&scanned.meta.path), &patch, cover_ref)
    {
        return updated;
    }

    // Fallback: update metadata + cover in memory so SQLite still indexes artwork and tags.
    let mut fallback = scanned.clone();
    fallback.meta.title = patch.title;
    fallback.meta.artist = patch.artist;
    fallback.meta.album = patch.album;
    fallback.meta.album_artist = patch.album_artist;
    fallback.meta.track_number = patch.track_number;
    fallback.meta.disc_number = patch.disc_number;
    fallback.meta.year = patch.year;
    fallback.meta.genre = patch.genre;
    if let Some((bytes, mime)) = cover_dl {
        let cover = build_scanned_cover(bytes, mime);
        fallback.meta.cover_hash = Some(cover.hash.clone());
        fallback.meta.sleeve_tint = Some(cover.tint_hex.clone());
        fallback.cover = Some(cover);
    }
    fallback
}

fn http_client() -> Result<reqwest::blocking::Client, LibraryError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| LibraryError::Io(std::io::Error::other(e.to_string())))
}

fn percent_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItunesResponse {
    #[serde(default)]
    results: Vec<ItunesResult>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItunesResult {
    track_name: Option<String>,
    artist_name: Option<String>,
    collection_name: Option<String>,
    primary_genre_name: Option<String>,
    release_date: Option<String>,
    track_number: Option<u32>,
    disc_number: Option<u32>,
    artwork_url100: Option<String>,
}

pub fn parse_itunes_search_json(json_str: &str) -> Result<Vec<OnlineMetadataMatch>, LibraryError> {
    let parsed: ItunesResponse = serde_json::from_str(json_str)?;
    let out = parsed
        .results
        .into_iter()
        .filter_map(|r| {
            let title = r.track_name?.trim().to_string();
            let artist = r.artist_name?.trim().to_string();
            if title.is_empty() || artist.is_empty() {
                return None;
            }
            let album = r
                .collection_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Single")
                .to_string();
            let year = r
                .release_date
                .as_deref()
                .and_then(|d| d.get(0..4))
                .and_then(|y| y.parse::<u16>().ok());
            let artwork_url = r
                .artwork_url100
                .map(|u| u.replace("100x100bb", "600x600bb"));
            Some(OnlineMetadataMatch {
                title,
                artist: artist.clone(),
                album,
                album_artist: Some(artist),
                track_number: r.track_number,
                disc_number: r.disc_number,
                year,
                genre: r.primary_genre_name,
                artwork_url,
                source: "iTunes".to_string(),
            })
        })
        .collect();
    Ok(out)
}

#[derive(Deserialize)]
struct MusicBrainzResponse {
    #[serde(default)]
    recordings: Vec<MbRecording>,
}

#[derive(Deserialize)]
struct MbRecording {
    title: Option<String>,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<MbArtistCredit>,
    #[serde(default)]
    releases: Vec<MbRelease>,
}

#[derive(Deserialize)]
struct MbArtistCredit {
    name: Option<String>,
}

#[derive(Deserialize)]
struct MbRelease {
    id: Option<String>,
    title: Option<String>,
    date: Option<String>,
}

pub fn parse_musicbrainz_json(json_str: &str) -> Result<Vec<OnlineMetadataMatch>, LibraryError> {
    let parsed: MusicBrainzResponse = serde_json::from_str(json_str)?;
    let out = parsed
        .recordings
        .into_iter()
        .filter_map(|rec| {
            let title = rec.title?.trim().to_string();
            let artist = rec
                .artist_credit
                .into_iter()
                .find_map(|c| c.name)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())?;
            let rel = rec.releases.into_iter().next();
            let (album, year, artwork_url) = match rel {
                Some(r) => {
                    let alb = r
                        .title
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Unknown Release")
                        .to_string();
                    let yr = r
                        .date
                        .as_deref()
                        .and_then(|d| d.get(0..4))
                        .and_then(|y| y.parse::<u16>().ok());
                    let art = r
                        .id
                        .map(|id| format!("https://coverartarchive.org/release/{id}/front-500"));
                    (alb, yr, art)
                }
                None => ("Single".to_string(), None, None),
            };
            Some(OnlineMetadataMatch {
                title,
                artist: artist.clone(),
                album,
                album_artist: Some(artist),
                track_number: None,
                disc_number: None,
                year,
                genre: None,
                artwork_url,
                source: "MusicBrainz".to_string(),
            })
        })
        .collect();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_messy_filenames_into_search_queries() {
        assert_eq!(
            clean_query_from_track("01 - soft_and_wet (Official Audio) [320kbps]", "Unknown Artist"),
            "soft and wet"
        );
        assert_eq!(
            clean_query_from_track("Soft and Wet (Lyric Video)", "Prince"),
            "Prince Soft and Wet"
        );
        assert_eq!(
            clean_query_from_track("Prince - Soft and Wet (HD)", "Prince"),
            "Prince - Soft and Wet"
        );
    }

    #[test]
    fn parses_itunes_search_json_and_upgrades_artwork_resolution() {
        let fixture = r#"{
            "resultCount": 1,
            "results": [{
                "trackName": "Soft and Wet",
                "artistName": "Prince",
                "collectionName": "For You",
                "primaryGenreName": "R&B/Soul",
                "releaseDate": "1978-04-07T12:00:00Z",
                "trackNumber": 3,
                "discNumber": 1,
                "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music114/v4/61/f4/a7/example/100x100bb.jpg"
            }]
        }"#;
        let matches = parse_itunes_search_json(fixture).expect("parse itunes fixture");
        assert_eq!(matches.len(), 1);
        let m = &matches[0];
        assert_eq!(m.title, "Soft and Wet");
        assert_eq!(m.artist, "Prince");
        assert_eq!(m.album, "For You");
        assert_eq!(m.year, Some(1978));
        assert_eq!(m.track_number, Some(3));
        assert_eq!(m.genre.as_deref(), Some("R&B/Soul"));
        assert_eq!(
            m.artwork_url.as_deref(),
            Some("https://is1-ssl.mzstatic.com/image/thumb/Music114/v4/61/f4/a7/example/600x600bb.jpg")
        );
        assert_eq!(m.source, "iTunes");
    }

    #[test]
    fn needs_enrichment_detects_missing_tags_or_cover() {
        let base = TrackMeta {
            id: "1".into(),
            path: "a.mp3".into(),
            folder: ".".into(),
            title: "Soft and Wet".into(),
            artist: "Prince".into(),
            album: "For You".into(),
            album_artist: None,
            track_number: Some(3),
            disc_number: Some(1),
            year: Some(1978),
            genre: None,
            composer: None,
            duration_ms: 180_000,
            codec: "MP3".into(),
            sample_rate_hz: 44_100,
            bit_depth: None,
            bitrate_kbps: 320,
            lossless: false,
            bpm: None,
            replay_gain_track_db: None,
            replay_gain_album_db: None,
            cover_hash: Some("abc".into()),
            sleeve_tint: None,
            added_at_unix: 0,
        };
        assert!(!needs_online_enrichment(&base));

        let mut no_cover = base.clone();
        no_cover.cover_hash = None;
        assert!(needs_online_enrichment(&no_cover));

        let mut unknown_artist = base;
        unknown_artist.artist = "Unknown Artist".into();
        assert!(needs_online_enrichment(&unknown_artist));
    }

    #[test]
    fn trusted_artwork_url_blocks_ssrf_and_non_https() {
        assert!(is_trusted_artwork_url(
            "https://is1-ssl.mzstatic.com/image/thumb/600x600bb.jpg"
        ));
        assert!(is_trusted_artwork_url(
            "https://coverartarchive.org/release/abc/front-500"
        ));
        assert!(is_trusted_artwork_url(
            "https://ia800100.us.archive.org/12/items/cover.jpg"
        ));
        assert!(!is_trusted_artwork_url("http://is1-ssl.mzstatic.com/a.jpg"));
        assert!(!is_trusted_artwork_url("file:///etc/passwd"));
        assert!(!is_trusted_artwork_url("https://127.0.0.1/admin"));
        assert!(!is_trusted_artwork_url("https://169.254.169.254/latest/meta-data/"));
        assert!(!is_trusted_artwork_url("https://localhost/secret"));
        assert!(!is_trusted_artwork_url("https://evil.example/cover.jpg"));
        assert!(!is_trusted_artwork_url("https://user:pass@is1-ssl.mzstatic.com/a.jpg"));
    }
}
