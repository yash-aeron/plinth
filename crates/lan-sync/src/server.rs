use crate::{ActivePin, RemoteTrackInfo};
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{FromRequestParts, Path, State, WebSocketUpgrade};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use library_db::{DeviceIdentity, LibraryDb, MergeSummary, PairedPeerRecord, SyncBundle};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::broadcast;
use tokio_util::io::ReaderStream;

#[derive(Clone)]
pub struct ServerState {
    pub db: Arc<Mutex<LibraryDb>>,
    pub identity: DeviceIdentity,
    pub port: Arc<Mutex<u16>>,
    pub active_pin: Arc<Mutex<ActivePin>>,
    pub ws_tx: broadcast::Sender<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeInfoPayload {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub port: u16,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
    pub pin: String,
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub address: String,
    pub port: u16,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResponse {
    pub token: String,
    pub device_id: String,
    pub name: String,
    pub platform: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeResponse {
    pub bundle: SyncBundle,
    pub merge_summary: MergeSummary,
}

pub fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/api/info", get(get_info))
        .route("/api/pair", post(post_pair))
        .route("/api/sync/exchange", post(post_sync_exchange))
        .route("/api/catalog", get(get_catalog))
        .route("/api/tracks/{id}/download", get(download_track))
        .route("/ws", get(ws_handler))
        .with_state(state)
}

async fn get_info(State(st): State<ServerState>) -> Json<NodeInfoPayload> {
    let port = st.port.lock().map(|p| *p).unwrap_or(0);
    Json(NodeInfoPayload {
        device_id: st.identity.device_id,
        name: st.identity.name,
        platform: st.identity.platform,
        port,
    })
}

async fn post_pair(
    State(st): State<ServerState>,
    Json(req): Json<PairRequest>,
) -> Result<Json<PairResponse>, (StatusCode, String)> {
    let valid_fields = !req.device_id.trim().is_empty()
        && req.device_id.len() <= 256
        && !req.name.trim().is_empty()
        && req.name.len() <= 256
        && !req.platform.trim().is_empty()
        && req.platform.len() <= 64
        && !req.address.trim().is_empty()
        && req.address.len() <= 256
        && crate::client::format_peer_base_url(&req.address, req.port).is_ok()
        && req.pin.trim().len() <= 16;
    if !valid_fields {
        return Err((StatusCode::BAD_REQUEST, "invalid pairing payload".into()));
    }

    let now = unix_now();
    {
        let mut pin_guard = st
            .active_pin
            .lock()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        if pin_guard.locked_until_unix > now {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                "pairing temporarily locked due to repeated invalid attempts".into(),
            ));
        }
        if pin_guard.expires_at_unix < now {
            return Err((StatusCode::UNAUTHORIZED, "pairing PIN expired".into()));
        }
        if !crate::ct_eq(&pin_guard.pin, req.pin.trim()) {
            pin_guard.failed_attempts = pin_guard.failed_attempts.saturating_add(1);
            if pin_guard.failed_attempts >= 5 {
                let mut rotated = crate::generate_pin_code();
                rotated.locked_until_unix = now + 60;
                *pin_guard = rotated;
                return Err((
                    StatusCode::TOO_MANY_REQUESTS,
                    "too many invalid pairing attempts; retry in 60s".into(),
                ));
            }
            return Err((StatusCode::UNAUTHORIZED, "invalid pairing PIN".into()));
        }
        // Single-use PIN: rotate immediately after a valid pairing exchange.
        *pin_guard = crate::generate_pin_code();
    }

    let token = crate::generate_bearer_token()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    {
        let db = st
            .db
            .lock()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        db.upsert_paired_peer(&PairedPeerRecord {
            device_id: req.device_id,
            name: req.name,
            platform: req.platform,
            address: req.address,
            port: req.port,
            token: token.clone(),
            paired_at_unix: now,
        })
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    let _ = st.ws_tx.send("peer_paired".into());

    Ok(Json(PairResponse {
        token,
        device_id: st.identity.device_id,
        name: st.identity.name,
        platform: st.identity.platform,
    }))
}

async fn post_sync_exchange(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(incoming): Json<SyncBundle>,
) -> Result<Json<ExchangeResponse>, (StatusCode, String)> {
    authorize(&st, &headers)?;

    let (bundle, merge_summary) = {
        let mut db = st
            .db
            .lock()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let summary = db
            .merge_sync_bundle(&incoming)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let local_bundle = db
            .export_sync_bundle()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        (local_bundle, summary)
    };

    let _ = st.ws_tx.send("sync_updated".into());
    Ok(Json(ExchangeResponse {
        bundle,
        merge_summary,
    }))
}

async fn get_catalog(
    State(st): State<ServerState>,
    headers: HeaderMap,
) -> Result<Json<Vec<RemoteTrackInfo>>, (StatusCode, String)> {
    authorize(&st, &headers)?;
    let tracks = {
        let db = st
            .db
            .lock()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        db.list_tracks()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    };

    let list = tracks
        .into_iter()
        .map(|t| {
            let file_name = std::path::Path::new(&t.path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("track.audio")
                .to_string();
            RemoteTrackInfo {
                id: t.id,
                title: t.title,
                artist: t.artist,
                album: t.album,
                duration_ms: t.duration_ms,
                codec: t.codec,
                sample_rate_hz: t.sample_rate_hz,
                bit_depth: t.bit_depth,
                bitrate_kbps: t.bitrate_kbps,
                lossless: t.lossless,
                file_name,
                replay_gain_track_db: t.replay_gain_track_db,
                replay_gain_album_db: t.replay_gain_album_db,
            }
        })
        .collect();
    Ok(Json(list))
}

async fn download_track(
    State(st): State<ServerState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    authorize(&st, &headers)?;

    let path_str = {
        let db = st
            .db
            .lock()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        db.get_track(&id)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .ok_or_else(|| (StatusCode::NOT_FOUND, "track not found".to_string()))?
            .path
    };

    let mut file = tokio::fs::File::open(&path_str)
        .await
        .map_err(|e| (StatusCode::NOT_FOUND, e.to_string()))?;
    let total = file
        .metadata()
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .len();

    let range_hdr = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());

    if let Some(raw_range) = range_hdr {
        if let Some((start, end)) = parse_byte_range(raw_range, total) {
            let len = end.saturating_sub(start) + 1;
            file.seek(std::io::SeekFrom::Start(start))
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            let stream = ReaderStream::new(file.take(len));
            return Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CONTENT_LENGTH, len.to_string())
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{end}/{total}"),
                )
                .header(header::CONTENT_TYPE, "application/octet-stream")
                .body(Body::from_stream(stream))
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
        }
        return Err((
            StatusCode::RANGE_NOT_SATISFIABLE,
            format!("bytes */{total}"),
        ));
    }

    let stream = ReaderStream::new(file);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total.to_string())
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(Body::from_stream(stream))
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

async fn ws_handler(
    State(st): State<ServerState>,
    mut parts: Parts,
) -> Result<Response, (StatusCode, String)> {
    authorize(&st, &parts.headers)?;
    let ws = WebSocketUpgrade::from_request_parts(&mut parts, &st)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(ws.on_upgrade(move |socket| handle_ws(socket, st)))
}

async fn handle_ws(mut socket: WebSocket, st: ServerState) {
    let mut rx = st.ws_tx.subscribe();
    while let Ok(msg) = rx.recv().await {
        if socket.send(Message::Text(msg.into())).await.is_err() {
            break;
        }
    }
}

fn authorize(
    st: &ServerState,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, String)> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim);

    let Some(token) = bearer.filter(|t| !t.is_empty()) else {
        return Err((StatusCode::UNAUTHORIZED, "missing bearer token".into()));
    };

    let peers = {
        let db = st
            .db
            .lock()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        db.list_paired_peers()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    };

    let mut matched = false;
    for peer in &peers {
        if crate::ct_eq(&peer.token, token) {
            matched = true;
        }
    }
    if !matched {
        return Err((StatusCode::UNAUTHORIZED, "unrecognized peer token".into()));
    }
    Ok(())
}

fn parse_byte_range(raw: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = raw.trim().strip_prefix("bytes=")?;
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        let suffix = end_s.trim().parse::<u64>().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start = start_s.trim().parse::<u64>().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.trim().is_empty() {
        total - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
