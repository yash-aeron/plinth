mod client;
mod discovery;
mod server;
mod stream_source;

pub use client::{
    download_track_resumable, exchange_sync, fetch_remote_catalog, generate_qr_svg, pair_with_peer,
};
pub use discovery::local_lan_ipv4;
pub use stream_source::HttpRangeMediaSource;

use discovery::MdnsDiscovery;
use library_db::{DeviceIdentity, LibraryDb, MergeSummary, PairedPeerRecord};
use serde::{Deserialize, Serialize};
use server::{build_router, ServerState};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::sync::broadcast;

/// Errors returned by LAN discovery, pairing, and transfer operations.
#[derive(Debug, Error)]
pub enum SyncError {
    #[error("mdns discovery error: {0}")]
    Discovery(String),
    #[error("pairing failed: {0}")]
    Pairing(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("database error: {0}")]
    Database(#[from] library_db::LibraryError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Lifecycle state of the local network sync service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    #[default]
    Idle,
    Discovering,
    Pairing,
    Syncing,
}

/// Discovered or paired device on the local Wi-Fi network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanPeer {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub address: String,
    pub port: u16,
    pub paired: bool,
    pub online: bool,
    pub last_seen_unix: i64,
}

/// Short-lived PIN/QR pairing payload exchanged over LAN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingCode {
    pub pin: String,
    pub device_id: String,
    pub expires_at_unix: i64,
}

#[derive(Debug, Clone)]
pub struct ActivePin {
    pub pin: String,
    pub expires_at_unix: i64,
    pub failed_attempts: u32,
    pub locked_until_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncNodeInfo {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub address: String,
    pub port: u16,
    pub pin: String,
    pub expires_at_unix: i64,
    pub qr_svg: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteTrackInfo {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub codec: String,
    pub sample_rate_hz: u32,
    pub bit_depth: Option<u8>,
    pub bitrate_kbps: u32,
    pub lossless: bool,
    pub file_name: String,
    pub replay_gain_track_db: Option<f32>,
    pub replay_gain_album_db: Option<f32>,
}

pub struct LanSyncService {
    db: Arc<Mutex<LibraryDb>>,
    identity: DeviceIdentity,
    address: String,
    port: Arc<Mutex<u16>>,
    active_pin: Arc<Mutex<ActivePin>>,
    discovery: MdnsDiscovery,
}

impl LanSyncService {
    pub fn start(db: Arc<Mutex<LibraryDb>>, bind_addr: &str) -> Result<Self, SyncError> {
        let identity = {
            let guard = db
                .lock()
                .map_err(|e| SyncError::Network(e.to_string()))?;
            guard.get_or_init_device_identity()?
        };

        let pin = generate_pin_code();
        let active_pin = Arc::new(Mutex::new(pin));
        let port_arc = Arc::new(Mutex::new(0u16));
        let (ws_tx, _) = broadcast::channel(32);

        let srv_state = ServerState {
            db: Arc::clone(&db),
            identity: identity.clone(),
            port: Arc::clone(&port_arc),
            active_pin: Arc::clone(&active_pin),
            ws_tx,
        };

        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<u16, String>>();
        let bind_owned = bind_addr.to_string();

        std::thread::Builder::new()
            .name("plinth-lan-axum".into())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                else {
                    let _ = ready_tx.send(Err("failed to create tokio runtime".into()));
                    return;
                };

                rt.block_on(async move {
                    let listener = match tokio::net::TcpListener::bind(&bind_owned).await {
                        Ok(l) => l,
                        Err(_) => match tokio::net::TcpListener::bind("0.0.0.0:0").await {
                            Ok(l) => l,
                            Err(e) => {
                                let _ = ready_tx.send(Err(e.to_string()));
                                return;
                            }
                        },
                    };
                    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(48_910);
                    if let Ok(mut p) = srv_state.port.lock() {
                        *p = actual_port;
                    }
                    let _ = ready_tx.send(Ok(actual_port));

                    let app = build_router(srv_state);
                    let _ = axum::serve(listener, app).await;
                });
            })
            .map_err(|e| SyncError::Network(e.to_string()))?;

        let port = ready_rx
            .recv()
            .map_err(|e| SyncError::Network(e.to_string()))?
            .map_err(SyncError::Network)?;

        let address = local_lan_ipv4();
        let discovery = MdnsDiscovery::start(&identity, port);

        Ok(Self {
            db,
            identity,
            address,
            port: port_arc,
            active_pin,
            discovery,
        })
    }

    pub fn node_info(&self) -> SyncNodeInfo {
        let port = self.port.lock().map(|p| *p).unwrap_or(0);
        let mut pin_guard = self.active_pin.lock().unwrap_or_else(|e| e.into_inner());
        let now = unix_now();
        if pin_guard.expires_at_unix <= now && pin_guard.locked_until_unix <= now {
            *pin_guard = generate_pin_code();
        }
        let qr_payload = format!(
            "plinth://pair?host={}&port={}&pin={}&id={}",
            self.address, port, pin_guard.pin, self.identity.device_id
        );
        SyncNodeInfo {
            device_id: self.identity.device_id.clone(),
            name: self.identity.name.clone(),
            platform: self.identity.platform.clone(),
            address: self.address.clone(),
            port,
            pin: pin_guard.pin.clone(),
            expires_at_unix: pin_guard.expires_at_unix,
            qr_svg: generate_qr_svg(&qr_payload),
        }
    }

    pub fn regenerate_pin(&self) -> SyncNodeInfo {
        if let Ok(mut pin_guard) = self.active_pin.lock() {
            *pin_guard = generate_pin_code();
        }
        self.node_info()
    }

    pub fn list_peers(&self) -> Result<Vec<LanPeer>, SyncError> {
        let saved = {
            let db = self.db.lock().map_err(|e| SyncError::Network(e.to_string()))?;
            db.list_paired_peers()?
        };
        let discovered: HashMap<String, LanPeer> = self
            .discovery
            .peers
            .lock()
            .map(|m| m.clone())
            .unwrap_or_default();

        let mut merged: HashMap<String, LanPeer> = discovered;
        for s in saved {
            if let Some(live) = merged.get_mut(&s.device_id) {
                live.paired = true;
                live.online = true;
            } else {
                merged.insert(
                    s.device_id.clone(),
                    LanPeer {
                        device_id: s.device_id,
                        name: s.name,
                        platform: s.platform,
                        address: s.address,
                        port: s.port,
                        paired: true,
                        online: false,
                        last_seen_unix: s.paired_at_unix,
                    },
                );
            }
        }
        let mut out: Vec<LanPeer> = merged.into_values().collect();
        out.sort_by(|a, b| b.paired.cmp(&a.paired).then_with(|| a.name.cmp(&b.name)));
        Ok(out)
    }

    pub fn pair_with(
        &self,
        address: &str,
        port: u16,
        pin: &str,
    ) -> Result<LanPeer, SyncError> {
        let local_port = self.port.lock().map(|p| *p).unwrap_or(0);
        let peer_rec = pair_with_peer(
            address,
            port,
            pin,
            &self.identity,
            &self.address,
            local_port,
        )?;
        {
            let db = self.db.lock().map_err(|e| SyncError::Network(e.to_string()))?;
            db.upsert_paired_peer(&peer_rec)?;
        }
        Ok(LanPeer {
            device_id: peer_rec.device_id,
            name: peer_rec.name,
            platform: peer_rec.platform,
            address: peer_rec.address,
            port: peer_rec.port,
            paired: true,
            online: true,
            last_seen_unix: peer_rec.paired_at_unix,
        })
    }

    pub fn unpair(&self, device_id: &str) -> Result<Vec<LanPeer>, SyncError> {
        {
            let db = self.db.lock().map_err(|e| SyncError::Network(e.to_string()))?;
            db.remove_paired_peer(device_id)?;
        }
        self.list_peers()
    }

    pub fn get_paired_record(&self, device_id: &str) -> Result<PairedPeerRecord, SyncError> {
        let mut record = {
            let db = self.db.lock().map_err(|e| SyncError::Network(e.to_string()))?;
            db.get_paired_peer(device_id)?
                .ok_or_else(|| SyncError::Pairing(format!("peer {device_id} is not paired")))?
        };
        if let Ok(peers) = self.discovery.peers.lock() {
            if let Some(live) = peers.get(device_id) {
                record.address = live.address.clone();
                record.port = live.port;
            }
        }
        Ok(record)
    }

    pub fn sync_with_peer(&self, device_id: &str) -> Result<MergeSummary, SyncError> {
        let peer = self.get_paired_record(device_id)?;
        let local_bundle = {
            let db = self.db.lock().map_err(|e| SyncError::Network(e.to_string()))?;
            db.export_sync_bundle()?
        };
        let (remote_bundle, remote_summary) = exchange_sync(&peer, &local_bundle)?;
        let local_summary = {
            let mut db = self.db.lock().map_err(|e| SyncError::Network(e.to_string()))?;
            db.merge_sync_bundle(&remote_bundle)?
        };
        Ok(MergeSummary {
            playlists_updated: local_summary.playlists_updated + remote_summary.playlists_updated,
            sessions_inserted: local_summary.sessions_inserted + remote_summary.sessions_inserted,
            sessions_skipped: local_summary.sessions_skipped + remote_summary.sessions_skipped,
        })
    }

    pub fn browse_peer_catalog(&self, device_id: &str) -> Result<Vec<RemoteTrackInfo>, SyncError> {
        let peer = self.get_paired_record(device_id)?;
        fetch_remote_catalog(&peer)
    }

    pub fn mirror_track<F>(
        &self,
        device_id: &str,
        track_id: &str,
        dest_dir: &Path,
        on_progress: F,
    ) -> Result<PathBuf, SyncError>
    where
        F: Fn(u64, u64),
    {
        client::validate_track_id(track_id)?;
        let peer = self.get_paired_record(device_id)?;
        let catalog = fetch_remote_catalog(&peer)?;
        let info = catalog
            .into_iter()
            .find(|t| t.id == track_id)
            .ok_or_else(|| SyncError::Network(format!("remote track not found: {track_id}")))?;
        // Prefix with the track id so same-named files from different albums never overwrite each other.
        let id_prefix: String = track_id.chars().take(8).collect();
        let safe_name = format!("{id_prefix}-{}", sanitize_filename(&info.file_name));
        let dest = dest_dir.join(&safe_name);
        let valid_child = dest.parent() == Some(dest_dir)
            && matches!(
                dest.file_name().and_then(|f| Path::new(f).components().next()),
                Some(std::path::Component::Normal(_))
            );
        if !valid_child {
            return Err(SyncError::Network("invalid remote filename".into()));
        }
        download_track_resumable(&peer, track_id, &dest, on_progress)
    }

    pub fn open_remote_stream(
        &self,
        device_id: &str,
        track_id: &str,
    ) -> Result<(RemoteTrackInfo, HttpRangeMediaSource), SyncError> {
        client::validate_track_id(track_id)?;
        let peer = self.get_paired_record(device_id)?;
        let catalog = fetch_remote_catalog(&peer)?;
        let info = catalog
            .into_iter()
            .find(|t| t.id == track_id)
            .ok_or_else(|| SyncError::Network(format!("remote track not found: {track_id}")))?;
        let base_url = client::format_peer_base_url(&peer.address, peer.port)?;
        let url = format!("{base_url}/api/tracks/{track_id}/download");
        let source = HttpRangeMediaSource::connect(url, peer.token)?;
        Ok((info, source))
    }
}

pub(crate) fn ct_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut diff = ab.len() ^ bb.len();
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

pub(crate) fn generate_bearer_token() -> Result<String, SyncError> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| SyncError::Network(format!("rng failed: {e}")))?;
    let mut hex = String::with_capacity(64);
    for b in raw {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok(hex)
}

fn sanitize_filename(name: &str) -> String {
    let mut cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", "_");
    }
    let trimmed = cleaned.trim_matches(|c: char| c == '.' || c == '_' || c.is_whitespace());
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return "track.audio".to_string();
    }
    let stem = trimmed.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    let name: String = trimmed.chars().take(180).collect();
    if reserved {
        format!("_{name}")
    } else {
        name
    }
}

pub(crate) fn generate_pin_code() -> ActivePin {
    let mut raw = [0u8; 4];
    let val = if getrandom::fill(&mut raw).is_ok() {
        u32::from_le_bytes(raw)
    } else {
        // Fallback only if OS RNG unexpectedly fails.
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1);
        let h = blake3::hash(&nanos.to_le_bytes());
        u32::from_le_bytes([h.as_bytes()[0], h.as_bytes()[1], h.as_bytes()[2], h.as_bytes()[3]])
    };
    let num = val % 900_000 + 100_000;
    ActivePin {
        pin: format!("{num:06}"),
        expires_at_unix: unix_now() + 600,
        failed_attempts: 0,
        locked_until_unix: 0,
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use audio_core::OpenedStream;
    use library_db::{PlaySession, ScannedTrack, TrackMeta};
    use std::fs::File;
    use std::io::Write;

    fn write_test_wav(path: &Path) {
        let sr = 44_100u32;
        let frames = 22_050u32;
        let data_bytes = frames * 4;
        let mut f = File::create(path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&sr.to_le_bytes()).unwrap();
        f.write_all(&(sr * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();
        for n in 0..frames {
            let v = (0.3 * ((n as f32 * 440.0 * 2.0 * std::f32::consts::PI) / sr as f32).sin()
                * i16::MAX as f32) as i16;
            f.write_all(&v.to_le_bytes()).unwrap();
            f.write_all(&v.to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn lan_sync_pair_exchange_download_and_range_stream_work_end_to_end() {
        let wav_path = std::env::temp_dir().join("plinth_lan_test.wav");
        write_test_wav(&wav_path);

        let mut db_server = LibraryDb::open_in_memory().unwrap();
        let trk = ScannedTrack {
            meta: TrackMeta {
                id: "trk-lan-1".into(),
                path: wav_path.to_string_lossy().to_string(),
                folder: std::env::temp_dir().to_string_lossy().to_string(),
                title: "LAN Test Tone".into(),
                artist: "Plinth".into(),
                album: "Bench".into(),
                album_artist: None,
                track_number: Some(1),
                disc_number: Some(1),
                year: Some(2026),
                genre: Some("Test".into()),
                composer: None,
                duration_ms: 500,
                codec: "WAV".into(),
                sample_rate_hz: 44_100,
                bit_depth: Some(16),
                bitrate_kbps: 1411,
                lossless: true,
                bpm: None,
                replay_gain_track_db: None,
                replay_gain_album_db: None,
                cover_hash: None,
                sleeve_tint: None,
                added_at_unix: unix_now(),
            },
            mtime_secs: 0,
            file_size: std::fs::metadata(&wav_path).unwrap().len() as i64,
            cover: None,
        };
        db_server
            .upsert_scanned_batch(&[trk], &[std::env::temp_dir().to_string_lossy().to_string()])
            .unwrap();
        db_server
            .create_static_playlist("Server Favs", &["trk-lan-1".into()])
            .unwrap();
        db_server
            .record_play_session(&PlaySession {
                id: "srv-sess-1".into(),
                track_id: "trk-lan-1".into(),
                device_id: "srv".into(),
                started_at_unix: unix_now(),
                listened_ms: 30_000,
                completion_ratio: 1.0,
                skipped: false,
            })
            .unwrap();

        let srv_service =
            LanSyncService::start(Arc::new(Mutex::new(db_server)), "127.0.0.1:0").unwrap();
        let srv_info = srv_service.node_info();
        assert!(srv_info.qr_svg.contains("<svg"));

        let db_client = Arc::new(Mutex::new(LibraryDb::open_in_memory().unwrap()));
        let cli_service = LanSyncService::start(db_client, "127.0.0.1:0").unwrap();

        // Wrong PIN rejected
        assert!(cli_service
            .pair_with("127.0.0.1", srv_info.port, "000000")
            .is_err());

        // Valid PIN succeeds
        let paired = cli_service
            .pair_with("127.0.0.1", srv_info.port, &srv_info.pin)
            .expect("pair with valid PIN");
        assert!(paired.paired);

        // Sync playlists & stats
        let merged = cli_service.sync_with_peer(&paired.device_id).unwrap();
        assert!(merged.playlists_updated >= 1);

        // Browse remote catalog
        let cat = cli_service.browse_peer_catalog(&paired.device_id).unwrap();
        assert_eq!(cat.len(), 1);
        assert_eq!(cat[0].id, "trk-lan-1");

        // Resumable download: pre-seed partial 1024 bytes
        let dl_dir = std::env::temp_dir().join("plinth_lan_dl");
        let _ = std::fs::create_dir_all(&dl_dir);
        let part = dl_dir.join("trk-lan-".to_string() + "-" + &wav_path.file_name().unwrap().to_string_lossy() + ".part");
        let full_bytes = std::fs::read(&wav_path).unwrap();
        std::fs::write(&part, &full_bytes[..1024]).unwrap();

        let downloaded = cli_service
            .mirror_track(&paired.device_id, "trk-lan-1", &dl_dir, |_, _| {})
            .expect("resumable mirror");
        assert_eq!(std::fs::read(&downloaded).unwrap(), full_bytes);

        // HTTP byte-range streaming fed into audio_core::OpenedStream
        let (info, source) = cli_service
            .open_remote_stream(&paired.device_id, "trk-lan-1")
            .expect("open remote HTTP range stream");
        assert_eq!(info.codec, "WAV");
        let stream = OpenedStream::open_source(Box::new(source), Some("wav"))
            .expect("symphonia probes HTTP range stream");
        assert_eq!(stream.sample_rate, 44_100);

        let _ = std::fs::remove_dir_all(&dl_dir);
        let _ = std::fs::remove_file(&wav_path);
    }

    #[test]
    fn security_hardening_blocks_traversal_injection_pin_bruteforce_and_unauth_ws() {
        assert_eq!(sanitize_filename("../../Windows/System32/evil.exe"), "Windows_System32_evil.exe");
        assert_eq!(sanitize_filename(".."), "track.audio");
        assert_eq!(sanitize_filename("track\0name.flac"), "track_name.flac");
        assert_eq!(sanitize_filename("CON.flac"), "_CON.flac");
        assert_eq!(sanitize_filename("com1.mp3"), "_com1.mp3");

        assert!(client::format_peer_base_url("192.168.1.10", 48910).is_ok());
        assert_eq!(
            client::format_peer_base_url("::1", 48910).unwrap(),
            "http://[::1]:48910"
        );
        assert!(client::format_peer_base_url("evil.com@127.0.0.1", 48910).is_err());
        assert!(client::format_peer_base_url("127.0.0.1/path", 48910).is_err());
        assert!(client::format_peer_base_url("127.0.0.1", 0).is_err());

        assert!(client::validate_track_id("trk-123_abc").is_ok());
        assert!(client::validate_track_id("../secret").is_err());
        assert!(client::validate_track_id("id?token=1").is_err());

        let db = Arc::new(Mutex::new(LibraryDb::open_in_memory().unwrap()));
        let srv = LanSyncService::start(db, "127.0.0.1:0").unwrap();
        let info = srv.node_info();
        let http = reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();

        // /ws rejects unauthenticated access (401).
        let ws_resp = http
            .get(format!("http://127.0.0.1:{}/ws", info.port))
            .send()
            .unwrap();
        assert_eq!(ws_resp.status(), reqwest::StatusCode::UNAUTHORIZED);

        // 5 wrong PINs trigger lockout + rotation; even the old valid PIN is rejected during lockout.
        for attempt in 0..5 {
            let r = http
                .post(format!("http://127.0.0.1:{}/api/pair", info.port))
                .json(&serde_json::json!({
                    "pin": "000000",
                    "deviceId": "attacker",
                    "name": "Attacker",
                    "platform": "linux",
                    "address": "127.0.0.1",
                    "port": 48910
                }))
                .send()
                .unwrap();
            if attempt < 4 {
                assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
            } else {
                assert_eq!(r.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);
            }
        }
        let locked_resp = http
            .post(format!("http://127.0.0.1:{}/api/pair", info.port))
            .json(&serde_json::json!({
                "pin": info.pin,
                "deviceId": "legit",
                "name": "Legit",
                "platform": "windows",
                "address": "127.0.0.1",
                "port": 48910
            }))
            .send()
            .unwrap();
        assert_eq!(locked_resp.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);

        // Reset via regenerate_pin and verify single-use PIN rotation + 256-bit token.
        if let Ok(mut guard) = srv.active_pin.lock() {
            guard.locked_until_unix = 0;
        }
        let fresh = srv.regenerate_pin();
        let paired_ok = http
            .post(format!("http://127.0.0.1:{}/api/pair", info.port))
            .json(&serde_json::json!({
                "pin": fresh.pin,
                "deviceId": "legit-2",
                "name": "Legit2",
                "platform": "windows",
                "address": "127.0.0.1",
                "port": 48910
            }))
            .send()
            .unwrap();
        assert_eq!(paired_ok.status(), reqwest::StatusCode::OK);
        let body: crate::server::PairResponse = paired_ok.json().unwrap();
        assert_eq!(body.token.len(), 64);

        // Reusing the same PIN fails (single-use rotation).
        let replay = http
            .post(format!("http://127.0.0.1:{}/api/pair", info.port))
            .json(&serde_json::json!({
                "pin": fresh.pin,
                "deviceId": "replay",
                "name": "Replay",
                "platform": "linux",
                "address": "127.0.0.1",
                "port": 48910
            }))
            .send()
            .unwrap();
        assert_eq!(replay.status(), reqwest::StatusCode::UNAUTHORIZED);
    }
}
