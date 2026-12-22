use crate::server::{ExchangeResponse, PairRequest, PairResponse};
use crate::{RemoteTrackInfo, SyncError};
use library_db::{DeviceIdentity, MergeSummary, PairedPeerRecord, SyncBundle};
use qrcode::render::svg;
use qrcode::QrCode;
use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_RANGE, RANGE};
use serde::de::DeserializeOwned;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_SYNC_JSON_BYTES: usize = 16 * 1024 * 1024;
const MAX_ERROR_TEXT_BYTES: usize = 8 * 1024;

fn read_bounded_bytes(
    resp: reqwest::blocking::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, SyncError> {
    let mut bytes = Vec::new();
    resp.take(max_bytes as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(SyncError::Network("peer response exceeded size limit".into()));
    }
    Ok(bytes)
}

fn read_bounded_json<T: DeserializeOwned>(
    resp: reqwest::blocking::Response,
    max_bytes: usize,
) -> Result<T, SyncError> {
    let bytes = read_bounded_bytes(resp, max_bytes)?;
    serde_json::from_slice(&bytes).map_err(|e| SyncError::Network(e.to_string()))
}

pub fn generate_qr_svg(payload: &str) -> String {
    match QrCode::new(payload.as_bytes()) {
        Ok(code) => code
            .render::<svg::Color>()
            .min_dimensions(120, 120)
            .quiet_zone(true)
            .dark_color(svg::Color("#1A1917"))
            .light_color(svg::Color("#F4F1EA"))
            .build(),
        Err(_) => String::new(),
    }
}

fn blocking_client() -> Result<Client, SyncError> {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| SyncError::Network(e.to_string()))
}

pub(crate) fn format_peer_base_url(address: &str, port: u16) -> Result<String, SyncError> {
    if port == 0 {
        return Err(SyncError::Network("invalid peer port".into()));
    }
    let host = address.trim();
    if host.is_empty() || host.len() > 253 {
        return Err(SyncError::Network("invalid peer address".into()));
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return Ok(match ip {
            std::net::IpAddr::V4(v4) => format!("http://{v4}:{port}"),
            std::net::IpAddr::V6(v6) => format!("http://[{v6}]:{port}"),
        });
    }
    let valid_hostname = !host.starts_with('.')
        && !host.ends_with('.')
        && !host.starts_with('-')
        && !host.ends_with('-')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    if !valid_hostname {
        return Err(SyncError::Network(format!("rejected invalid peer address: {host}")));
    }
    Ok(format!("http://{host}:{port}"))
}

pub(crate) fn validate_track_id(track_id: &str) -> Result<(), SyncError> {
    let valid = !track_id.is_empty()
        && track_id.len() <= 128
        && track_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return Err(SyncError::Network("invalid remote track id".into()));
    }
    Ok(())
}

pub fn pair_with_peer(
    address: &str,
    port: u16,
    pin: &str,
    local_identity: &DeviceIdentity,
    local_address: &str,
    local_port: u16,
) -> Result<PairedPeerRecord, SyncError> {
    let client = blocking_client()?;
    let base_url = format_peer_base_url(address, port)?;
    let url = format!("{base_url}/api/pair");
    let resp = client
        .post(&url)
        .json(&PairRequest {
            pin: pin.trim().to_string(),
            device_id: local_identity.device_id.clone(),
            name: local_identity.name.clone(),
            platform: local_identity.platform.clone(),
            address: local_address.to_string(),
            port: local_port,
        })
        .send()
        .map_err(|e| SyncError::Pairing(e.to_string()))?;

    if !resp.status().is_success() {
        let txt = read_bounded_bytes(resp, MAX_ERROR_TEXT_BYTES)
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        return Err(SyncError::Pairing(if txt.is_empty() {
            "peer rejected pairing request".into()
        } else {
            txt
        }));
    }

    let body: PairResponse =
        read_bounded_json(resp, MAX_SYNC_JSON_BYTES).map_err(|e| SyncError::Pairing(e.to_string()))?;

    Ok(PairedPeerRecord {
        device_id: body.device_id,
        name: body.name,
        platform: body.platform,
        address: address.to_string(),
        port,
        token: body.token,
        paired_at_unix: unix_now(),
    })
}

pub fn exchange_sync(
    peer: &PairedPeerRecord,
    local_bundle: &SyncBundle,
) -> Result<(SyncBundle, MergeSummary), SyncError> {
    let client = blocking_client()?;
    let base_url = format_peer_base_url(&peer.address, peer.port)?;
    let url = format!("{base_url}/api/sync/exchange");
    let resp = client
        .post(&url)
        .header(AUTHORIZATION, format!("Bearer {}", peer.token))
        .json(local_bundle)
        .send()
        .map_err(|e| SyncError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(SyncError::Network(format!(
            "sync exchange failed with status {}",
            resp.status()
        )));
    }

    let body: ExchangeResponse = read_bounded_json(resp, MAX_SYNC_JSON_BYTES)?;
    Ok((body.bundle, body.merge_summary))
}

pub fn fetch_remote_catalog(peer: &PairedPeerRecord) -> Result<Vec<RemoteTrackInfo>, SyncError> {
    let client = blocking_client()?;
    let base_url = format_peer_base_url(&peer.address, peer.port)?;
    let url = format!("{base_url}/api/catalog");
    let resp = client
        .get(&url)
        .header(AUTHORIZATION, format!("Bearer {}", peer.token))
        .send()
        .map_err(|e| SyncError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(SyncError::Network(format!(
            "catalog request failed with status {}",
            resp.status()
        )));
    }

    read_bounded_json::<Vec<RemoteTrackInfo>>(resp, MAX_SYNC_JSON_BYTES)
}

pub fn download_track_resumable<F>(
    peer: &PairedPeerRecord,
    track_id: &str,
    dest_path: &Path,
    on_progress: F,
) -> Result<PathBuf, SyncError>
where
    F: Fn(u64, u64),
{
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let part_path = dest_path.with_extension(format!(
        "{}.part",
        dest_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("audio")
    ));

    validate_track_id(track_id)?;
    let mut existing_len = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
    let client = blocking_client()?;
    let base_url = format_peer_base_url(&peer.address, peer.port)?;
    let url = format!("{base_url}/api/tracks/{track_id}/download");

    let mut req = client
        .get(&url)
        .header(AUTHORIZATION, format!("Bearer {}", peer.token));
    if existing_len > 0 {
        req = req.header(RANGE, format!("bytes={existing_len}-"));
    }

    let mut resp = req.send().map_err(|e| SyncError::Network(e.to_string()))?;
    if resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && existing_len > 0 {
        let _ = fs::remove_file(&part_path);
        existing_len = 0;
        resp = client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {}", peer.token))
            .send()
            .map_err(|e| SyncError::Network(e.to_string()))?;
    }
    if !resp.status().is_success() {
        return Err(SyncError::Network(format!(
            "download failed with status {}",
            resp.status()
        )));
    }

    let is_partial = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    if is_partial {
        let expected = format!("bytes {existing_len}-");
        let starts_ok = resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim().starts_with(&expected));
        if !starts_ok {
            let _ = fs::remove_file(&part_path);
            return Err(SyncError::Network("peer returned a mismatched byte range".into()));
        }
    }
    let total_bytes = if is_partial {
        resp.headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit_once('/').and_then(|(_, t)| t.parse::<u64>().ok()))
            .unwrap_or_else(|| existing_len + resp.content_length().unwrap_or(0))
    } else {
        resp.content_length().unwrap_or(0)
    };

    let mut file = if is_partial && existing_len > 0 {
        OpenOptions::new().create(true).append(true).open(&part_path)?
    } else {
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)?
    };

    let mut downloaded = if is_partial { existing_len } else { 0 };
    on_progress(downloaded, total_bytes);

    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| SyncError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        downloaded += n as u64;
        on_progress(downloaded, total_bytes);
    }
    file.flush()?;
    drop(file);

    if dest_path.exists() {
        let _ = fs::remove_file(dest_path);
    }
    fs::rename(&part_path, dest_path)?;
    Ok(dest_path.to_path_buf())
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
