PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS watched_folders (
    path TEXT PRIMARY KEY,
    added_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS covers (
    hash TEXT PRIMARY KEY,
    mime TEXT NOT NULL,
    data BLOB NOT NULL,
    tint_hex TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tracks (
    id TEXT PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    folder TEXT NOT NULL,
    mtime_secs INTEGER NOT NULL,
    file_size INTEGER NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    album TEXT NOT NULL,
    album_artist TEXT,
    track_number INTEGER,
    disc_number INTEGER,
    year INTEGER,
    genre TEXT,
    composer TEXT,
    duration_ms INTEGER NOT NULL,
    codec TEXT NOT NULL,
    sample_rate_hz INTEGER NOT NULL,
    bit_depth INTEGER,
    bitrate_kbps INTEGER NOT NULL,
    lossless INTEGER NOT NULL,
    bpm INTEGER,
    replay_gain_track_db REAL,
    replay_gain_album_db REAL,
    cover_hash TEXT REFERENCES covers(hash) ON DELETE SET NULL,
    sleeve_tint TEXT,
    added_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album, disc_number, track_number);
CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
CREATE INDEX IF NOT EXISTS idx_tracks_folder ON tracks(folder);

CREATE VIRTUAL TABLE IF NOT EXISTS tracks_fts USING fts5(
    title,
    artist,
    album,
    genre,
    path,
    content='tracks',
    content_rowid='rowid'
);

CREATE TRIGGER IF NOT EXISTS tracks_ai AFTER INSERT ON tracks BEGIN
    INSERT INTO tracks_fts(rowid, title, artist, album, genre, path)
    VALUES (new.rowid, new.title, new.artist, new.album, COALESCE(new.genre, ''), new.path);
END;

CREATE TRIGGER IF NOT EXISTS tracks_ad AFTER DELETE ON tracks BEGIN
    INSERT INTO tracks_fts(tracks_fts, rowid, title, artist, album, genre, path)
    VALUES ('delete', old.rowid, old.title, old.artist, old.album, COALESCE(old.genre, ''), old.path);
END;

CREATE TRIGGER IF NOT EXISTS tracks_au AFTER UPDATE ON tracks BEGIN
    INSERT INTO tracks_fts(tracks_fts, rowid, title, artist, album, genre, path)
    VALUES ('delete', old.rowid, old.title, old.artist, old.album, COALESCE(old.genre, ''), old.path);
    INSERT INTO tracks_fts(rowid, title, artist, album, genre, path)
    VALUES (new.rowid, new.title, new.artist, new.album, COALESCE(new.genre, ''), new.path);
END;

CREATE TABLE IF NOT EXISTS waveforms (
    track_id TEXT PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    peaks_json TEXT NOT NULL,
    computed_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS playlists (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    is_smart INTEGER NOT NULL DEFAULT 0,
    rules_json TEXT,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS playlist_tracks (
    playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, track_id)
);

CREATE TABLE IF NOT EXISTS play_sessions (
    id TEXT PRIMARY KEY,
    track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    started_at_unix INTEGER NOT NULL,
    listened_ms INTEGER NOT NULL,
    completion_ratio REAL NOT NULL,
    skipped INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS eq_presets (
    name TEXT PRIMARY KEY,
    preamp_db REAL NOT NULL,
    bands_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS app_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS paired_peers (
    device_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    platform TEXT NOT NULL,
    address TEXT NOT NULL,
    port INTEGER NOT NULL,
    token TEXT NOT NULL,
    paired_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_play_sessions_started ON play_sessions(started_at_unix);

CREATE TABLE IF NOT EXISTS liked_tracks (
    track_id TEXT PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    liked_at INTEGER NOT NULL
);
