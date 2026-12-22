use crate::scanner::{parse_audio_file, ScannedTrack};
use crate::LibraryError;
use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::{Accessor, AudioFile, TaggedFileExt};
use lofty::tag::{ItemKey, Tag};
use serde::Deserialize;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAX_LOCAL_COVER_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackTagUpdate {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub composer: Option<String>,
    pub bpm: Option<u16>,
    pub comment: Option<String>,
    pub cover_image_path: Option<String>,
}

/// Writes metadata and optional front cover image directly to an audio file via `lofty`,
/// then re-parses the file so SQLite stays synchronized with on-disk tags.
pub fn write_track_tags(path: &Path, patch: &TrackTagUpdate) -> Result<ScannedTrack, LibraryError> {
    write_track_tags_with_cover(path, patch, None)
}

/// Writes metadata and optional cover art (in-memory bytes or file path) directly via `lofty`,
/// then re-parses the file so SQLite stays synchronized with on-disk tags.
pub fn write_track_tags_with_cover(
    path: &Path,
    patch: &TrackTagUpdate,
    cover: Option<(&[u8], &str)>,
) -> Result<ScannedTrack, LibraryError> {
    let mut tagged = lofty::read_from_path(path)
        .map_err(|e| LibraryError::Io(std::io::Error::other(e.to_string())))?;

    let primary_type = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(primary_type));
    }

    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| LibraryError::Io(std::io::Error::other("unable to access primary tag")))?;

    tag.set_title(patch.title.trim().to_string());
    tag.set_artist(patch.artist.trim().to_string());
    tag.set_album(patch.album.trim().to_string());

    set_or_remove_text(tag, ItemKey::AlbumArtist, patch.album_artist.as_deref());
    set_or_remove_text(tag, ItemKey::Composer, patch.composer.as_deref());
    set_or_remove_text(
        tag,
        ItemKey::Bpm,
        patch.bpm.map(|b| b.to_string()).as_deref(),
    );

    match patch.track_number {
        Some(n) => tag.set_track(n),
        None => tag.remove_track(),
    }
    match patch.disc_number {
        Some(n) => tag.set_disk(n),
        None => tag.remove_disk(),
    }
    match patch.year {
        Some(y) => tag.set_year(y as u32),
        None => tag.remove_year(),
    }
    match patch.genre.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(g) => tag.set_genre(g.to_string()),
        None => tag.remove_genre(),
    }
    match patch.comment.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(c) => tag.set_comment(c.to_string()),
        None => tag.remove_comment(),
    }

    if let Some((bytes, mime_str)) = cover {
        let mime = match mime_str {
            m if m.contains("png") => MimeType::Png,
            m if m.contains("webp") => MimeType::Unknown("image/webp".to_string()),
            _ => MimeType::Jpeg,
        };
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(Picture::new_unchecked(
            PictureType::CoverFront,
            Some(mime),
            None,
            bytes.to_vec(),
        ));
    } else if let Some(ref img_path_str) = patch.cover_image_path {
        let img_path = Path::new(img_path_str);
        let ext = img_path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        let mime = match ext.as_deref() {
            Some("png") => MimeType::Png,
            Some("webp") => MimeType::Unknown("image/webp".to_string()),
            Some("jpg") | Some("jpeg") => MimeType::Jpeg,
            _ => {
                return Err(LibraryError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "cover image must be a .jpg, .jpeg, .png, or .webp file",
                )));
            }
        };
        let mut bytes = Vec::new();
        File::open(img_path)?
            .take(MAX_LOCAL_COVER_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_LOCAL_COVER_BYTES {
            return Err(LibraryError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "cover image must be non-empty and at most 8 MiB",
            )));
        }
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(Picture::new_unchecked(
            PictureType::CoverFront,
            Some(mime),
            None,
            bytes,
        ));
    }

    tagged
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| LibraryError::Io(std::io::Error::other(e.to_string())))?;

    parse_audio_file(path)
        .ok_or_else(|| LibraryError::Io(std::io::Error::other("failed to re-parse updated audio file")))
}

fn set_or_remove_text(tag: &mut Tag, key: ItemKey, val: Option<&str>) {
    match val.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => {
            tag.insert_text(key, v.to_string());
        }
        None => {
            tag.remove_key(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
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
    fn writes_and_rereads_tags_on_wav_via_lofty() {
        let wav_path = std::env::temp_dir().join("plinth_tag_test.wav");
        write_minimal_wav(&wav_path);

        let patch = TrackTagUpdate {
            title: "Edited Title".into(),
            artist: "Edited Artist".into(),
            album: "Edited Album".into(),
            album_artist: Some("Edited Artist".into()),
            track_number: Some(3),
            disc_number: Some(1),
            year: Some(2024),
            genre: Some("Ambient".into()),
            composer: Some("Test Composer".into()),
            bpm: Some(92),
            comment: Some("Remastered transfer".into()),
            cover_image_path: None,
        };

        let scanned = write_track_tags(&wav_path, &patch).expect("write tags");
        assert_eq!(scanned.meta.title, "Edited Title");
        assert_eq!(scanned.meta.artist, "Edited Artist");
        assert_eq!(scanned.meta.album, "Edited Album");
        assert_eq!(scanned.meta.year, Some(2024));

        let _ = fs::remove_file(&wav_path);
    }
}
