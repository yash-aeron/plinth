use crate::SyncError;
use audio_core::MediaSource;
use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_RANGE, RANGE};
use std::io::{self, Read, Seek, SeekFrom};
use std::time::Duration;

const CHUNK_SIZE: usize = 256 * 1024;

/// Seekable `audio_core::MediaSource` backed by HTTP `206 Partial Content` range requests
/// with a 256 KiB read-ahead cache for zero-copy LAN audio streaming.
pub struct HttpRangeMediaSource {
    client: Client,
    url: String,
    token: String,
    total_len: u64,
    pos: u64,
    buf_start: u64,
    buf: Vec<u8>,
}

impl HttpRangeMediaSource {
    pub fn connect(url: String, token: String) -> Result<Self, SyncError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| SyncError::Network(e.to_string()))?;

        let resp = client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header(RANGE, "bytes=0-0")
            .send()
            .map_err(|e| SyncError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(SyncError::Network(format!(
                "remote stream rejected with status {}",
                resp.status()
            )));
        }

        let total_len = parse_total_from_headers(resp.headers())
            .or_else(|| resp.content_length())
            .ok_or_else(|| SyncError::Network("missing Content-Range / Content-Length".into()))?;

        Ok(Self {
            client,
            url,
            token,
            total_len,
            pos: 0,
            buf_start: 0,
            buf: Vec::new(),
        })
    }

    fn fill_cache_at(&mut self, offset: u64) -> io::Result<()> {
        if offset >= self.total_len {
            self.buf.clear();
            self.buf_start = offset;
            return Ok(());
        }
        let end = (offset + CHUNK_SIZE as u64 - 1).min(self.total_len.saturating_sub(1));
        let range_hdr = format!("bytes={offset}-{end}");
        let resp = self
            .client
            .get(&self.url)
            .header(AUTHORIZATION, format!("Bearer {}", self.token))
            .header(RANGE, range_hdr)
            .send()
            .map_err(|e| io::Error::other(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(io::Error::other(format!(
                "range fetch failed with status {}",
                resp.status()
            )));
        }
        if offset > 0 && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            return Err(io::Error::other(format!(
                "expected 206 Partial Content for offset {offset}, got {}",
                resp.status()
            )));
        }
        let max_bytes = CHUNK_SIZE * 2;
        let mut buf = Vec::with_capacity(CHUNK_SIZE.min(max_bytes));
        resp.take(max_bytes as u64).read_to_end(&mut buf)?;
        self.buf_start = offset;
        self.buf = buf;
        Ok(())
    }
}

impl Read for HttpRangeMediaSource {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.total_len || dst.is_empty() {
            return Ok(0);
        }
        let buf_end = self.buf_start + self.buf.len() as u64;
        if self.pos < self.buf_start || self.pos >= buf_end {
            self.fill_cache_at(self.pos)?;
        }
        if self.buf.is_empty() {
            return Ok(0);
        }
        let rel = (self.pos - self.buf_start) as usize;
        let avail = self.buf.len().saturating_sub(rel);
        let to_copy = avail.min(dst.len());
        dst[..to_copy].copy_from_slice(&self.buf[rel..rel + to_copy]);
        self.pos += to_copy as u64;
        Ok(to_copy)
    }
}

impl Seek for HttpRangeMediaSource {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        let next = match style {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => self.total_len as i128 + d as i128,
        };
        if next < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "negative seek position",
            ));
        }
        self.pos = (next as u64).min(self.total_len);
        Ok(self.pos)
    }
}

impl MediaSource for HttpRangeMediaSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.total_len)
    }
}

fn parse_total_from_headers(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    let raw = headers.get(CONTENT_RANGE)?.to_str().ok()?;
    let (_, total_str) = raw.rsplit_once('/')?;
    total_str.trim().parse::<u64>().ok()
}
