mod db;
mod demo;
mod lyrics;
mod online_meta;
mod playlists;
mod scanner;
mod stats;
mod tagger;

pub use db::LibraryDb;
pub use demo::ensure_demo_track;
pub use lyrics::{
    find_sidecar_lrc, import_sidecar_lyrics, is_importable_lyrics_file, is_lyrics_file,
    load_track_lyrics, parse_lrc, save_sidecar_lyrics_text, LyricLine, TrackLyrics,
};
pub use online_meta::{
    clean_query_from_track, enrich_scanned_track, fetch_online_lyrics, needs_online_enrichment,
    search_online_metadata, OnlineLyricsMatch, OnlineMetadataMatch,
};
pub use playlists::{
    PlaylistDetail, SavedEqPreset, SmartField, SmartOp, SmartPlaylistSpec, SmartRule,
};
pub use scanner::{
    build_scanned_cover, compute_muted_tint_hex, is_supported_audio, parse_audio_file,
    scan_folders, ScannedCover, ScannedTrack, SUPPORTED_EXTENSIONS,
};
pub use stats::{
    BucketCount, DeviceIdentity, HeatmapDay, LibraryHealth, ListeningStatsReport, MergeSummary,
    PairedPeerRecord, RankedAlbum, RankedEntity, RankedTrack, RecapCard, SyncBundle, SyncPlaylist,
    SyncTrackHint,
};
pub use tagger::{write_track_tags, write_track_tags_with_cover, TrackTagUpdate};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by library scanning, tag editing, and SQLite queries.
#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Time window filter for local listening statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ListeningRange {
    Today,
    Days7,
    #[default]
    Days30,
    Year,
    AllTime,
}

/// Core indexed metadata for a local audio track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMeta {
    pub id: String,
    pub path: String,
    pub folder: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub composer: Option<String>,
    pub duration_ms: u64,
    pub codec: String,
    pub sample_rate_hz: u32,
    pub bit_depth: Option<u8>,
    pub bitrate_kbps: u32,
    pub lossless: bool,
    pub bpm: Option<u16>,
    pub replay_gain_track_db: Option<f32>,
    pub replay_gain_album_db: Option<f32>,
    pub cover_hash: Option<String>,
    pub sleeve_tint: Option<String>,
    pub added_at_unix: i64,
}

/// Aggregated album summary for catalog browsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    pub track_count: u32,
    pub total_duration_ms: u64,
    pub cover_hash: Option<String>,
    pub sleeve_tint: Option<String>,
}

/// Aggregated artist summary for catalog browsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSummary {
    pub name: String,
    pub track_count: u32,
    pub album_count: u32,
    pub total_duration_ms: u64,
}

/// Aggregated folder summary for directory-tree browsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSummary {
    pub folder: String,
    pub track_count: u32,
    pub total_duration_ms: u64,
}

/// Summary returned after scanning watched folders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub scanned_files: usize,
    pub indexed_tracks: usize,
    pub removed_tracks: usize,
    pub covers_cached: usize,
}

/// User-curated or rule-driven playlist metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub track_count: u32,
    pub is_smart: bool,
    pub updated_at_unix: i64,
}

/// Recorded local listening session used to build editorial stats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySession {
    pub id: String,
    pub track_id: String,
    pub device_id: String,
    pub started_at_unix: i64,
    pub listened_ms: u64,
    pub completion_ratio: f32,
    pub skipped: bool,
}
