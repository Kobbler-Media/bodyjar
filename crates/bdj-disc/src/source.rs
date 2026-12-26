//! Random access to the bytes of a disc image, in a local file, in memory or over HTTP.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

#[cfg(unix)]
use std::os::unix::fs::FileExt;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::error::{Error, Result};

pub const SECTOR_SIZE: usize = 2048;

const HTTP_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HTTP_READ_TIMEOUT: Duration = Duration::from_secs(30);
const HTTP_MAX_ATTEMPTS: usize = 3;
const HTTP_RETRY_BACKOFF: Duration = Duration::from_millis(50);

fn with_retries<T>(mut operation: impl FnMut() -> Result<T>) -> Result<T> {
    let mut last_err = None;
    for attempt in 0..HTTP_MAX_ATTEMPTS {
        if attempt > 0 {
            let backoff = HTTP_RETRY_BACKOFF * 2u32.pow((attempt - 1) as u32);
            std::thread::sleep(backoff);
        }
        match operation() {
            Ok(value) => return Ok(value),
            Err(error) => last_err = Some(error),
        }
    }
    Err(last_err.unwrap_or_else(|| Error::Http("range request failed".into())))
}

/// Random access to the bytes of an image or file.
///
/// A read must fill `buf` or fail; a short read is an error.
pub trait DiscSource: Send + Sync {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()>;

    /// Total size in bytes; 0 when it cannot be found out.
    fn len(&self) -> u64;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads one 2048-byte sector, counted from 0. Fails past the end.
    fn read_sector(&self, n: u64) -> Result<Vec<u8>> {
        let mut buf = vec![0; SECTOR_SIZE];
        self.read_at(n.saturating_mul(SECTOR_SIZE as u64), &mut buf)?;
        Ok(buf)
    }
}

/// A disc image or drive opened as a local file.
pub struct LocalDiscSource {
    file: File,
    len: u64,
}

impl LocalDiscSource {
    /// Opens `path` read-only.
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        // Drives have no length in their metadata.
        let len = file.seek(SeekFrom::End(0))?;
        Ok(Self { file, len })
    }
}

impl DiscSource for LocalDiscSource {
    #[cfg(unix)]
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.file.read_exact_at(buf, offset)?;
        Ok(())
    }

    // `pread` is Unix only.
    #[cfg(not(unix))]
    fn read_at(&self, _offset: u64, _buf: &mut [u8]) -> Result<()> {
        Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "LocalDiscSource::read_at needs std::os::unix::fs::FileExt (pread)",
        )))
    }

    fn len(&self) -> u64 {
        self.len
    }
}

/// A disc image read by HTTP range requests, with a few retries.
///
/// A server that ignores `Range` still works, but every read then downloads the image up to that
/// point.
pub struct HttpRangeSource {
    agent: ureq::Agent,
    url: String,
    /// 0 until a probe has found the size.
    probed_len: AtomicU64,
}

impl HttpRangeSource {
    /// Creates a source for `base_url`. No request is made until the first read or
    /// [`len`](DiscSource::len).
    pub fn new(base_url: &str) -> Result<Self> {
        Self::with_timeouts(base_url, HTTP_CONNECT_TIMEOUT, HTTP_READ_TIMEOUT)
    }

    /// `read_timeout` limits the headers, the body and the whole exchange, so a stalled server
    /// fails.
    fn with_timeouts(
        base_url: &str,
        connect_timeout: Duration,
        read_timeout: Duration,
    ) -> Result<Self> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(read_timeout))
            .timeout_connect(Some(connect_timeout))
            .timeout_recv_response(Some(read_timeout))
            .timeout_recv_body(Some(read_timeout))
            .build();
        Ok(Self {
            agent: ureq::Agent::new_with_config(config),
            url: base_url.to_string(),
            probed_len: AtomicU64::new(0),
        })
    }

    fn fetch(&self, offset: u64, end: u64, buf: &mut [u8]) -> Result<()> {
        let header = format!("bytes={offset}-{end}");
        with_retries(|| {
            let resp = self
                .agent
                .get(&self.url)
                .header("Range", &header)
                .call()
                .map_err(|error| Error::Http(error.to_string()))?;
            let status = resp.status();
            let headers = resp.headers().clone();
            if status.as_u16() == 206 {
                // A body for another range would silently corrupt what the parsers read.
                expect_content_range(
                    header_to_str(headers.get("Content-Range")),
                    offset,
                    end,
                    &header,
                )?;
                let expected_len = end
                    .checked_sub(offset)
                    .and_then(|len| len.checked_add(1))
                    .ok_or_else(|| Error::Http(format!("range length overflows u64: {header}")))?;
                // Chunked responses have no Content-Length; `read_full` still catches a short body.
                validate_content_length(
                    header_to_str(headers.get("Content-Length")),
                    expected_len,
                    &header,
                )?;
                let mut body = resp.into_body().into_reader();
                return read_full(&mut body, buf).map_err(Error::from);
            }
            if status.as_u16() == 200 {
                // The server ignored Range and sent the whole image.
                let mut body = resp.into_body().into_reader();
                let mut skipped = 0u64;
                while skipped < offset {
                    let n = std::io::copy(
                        &mut body.by_ref().take(offset - skipped),
                        &mut std::io::sink(),
                    )?;
                    if n == 0 {
                        break;
                    }
                    skipped += n;
                }
                if skipped < offset {
                    return Err(Error::Http(format!(
                        "server ignored Range and body is shorter than {offset}"
                    )));
                }
                return read_full(&mut body, buf).map_err(Error::from);
            }
            Err(Error::Http(format!("HTTP {status} for range {header}")))
        })
    }

    /// Asks for one byte: a 206 answer has the size in Content-Range, a 200 answer in
    /// Content-Length.
    fn probe_len(&self) -> u64 {
        let cached = self.probed_len.load(Ordering::Relaxed);
        if cached != 0 {
            return cached;
        }
        let total = with_retries(|| {
            let resp = self
                .agent
                .get(&self.url)
                .header("Range", "bytes=0-0")
                .call()
                .map_err(|error| Error::Http(error.to_string()))?;
            let status = resp.status().as_u16();
            let headers = resp.headers().clone();
            drop(resp);
            match status {
                206 => {
                    let content_range = expect_content_range(
                        header_to_str(headers.get("Content-Range")),
                        0,
                        0,
                        "bytes=0-0",
                    )?;
                    validate_content_length(
                        header_to_str(headers.get("Content-Length")),
                        1,
                        "bytes=0-0",
                    )?;
                    Ok(content_range.total)
                }
                200 => header_to_str(headers.get("Content-Length"))
                    .and_then(|value| parse_decimal(value.trim()))
                    .map(Some)
                    .ok_or_else(|| {
                        Error::Http("200 length probe has no valid Content-Length".to_string())
                    }),
                _ => Err(Error::Http(format!(
                    "HTTP {status} for length probe bytes=0-0"
                ))),
            }
        })
        .ok()
        .flatten()
        .unwrap_or(0);
        self.probed_len.store(total, Ordering::Relaxed);
        total
    }
}

impl DiscSource for HttpRangeSource {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let end = offset
            .checked_add(buf.len() as u64 - 1)
            .ok_or_else(|| Error::Http("range overflows u64".into()))?;
        self.fetch(offset, end, buf)
    }

    fn len(&self) -> u64 {
        self.probe_len()
    }
}

fn read_full(mut body: impl Read, buf: &mut [u8]) -> std::io::Result<()> {
    body.read_exact(buf)
}

fn header_to_str(value: Option<&ureq::http::HeaderValue>) -> Option<&str> {
    value.and_then(|v| v.to_str().ok())
}

fn parse_decimal(value: &str) -> Option<u64> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok()
}

/// A `Content-Range` response header. `total` is `None` when the server sent `*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ContentRange {
    start: u64,
    end: u64,
    total: Option<u64>,
}

/// Accepts only `bytes start-end/total`, which is what a single-range request must be answered
/// with.
fn parse_content_range(header: Option<&str>) -> Option<ContentRange> {
    let value = header?.trim();
    let whitespace = value.find(|c: char| c.is_whitespace())?;
    let (unit, rest) = value.split_at(whitespace);
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let rest = rest.trim_start();
    if rest.is_empty() || rest.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    let (range, total) = rest.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    if start.is_empty() || end.is_empty() || end.contains('-') {
        return None;
    }
    let start = parse_decimal(start)?;
    let end = parse_decimal(end)?;
    if end < start {
        return None;
    }
    // A range containing u64::MAX bytes cannot have a u64 Content-Length.
    end.checked_sub(start)?.checked_add(1)?;
    let total = if total == "*" {
        None
    } else {
        let total = parse_decimal(total)?;
        if end >= total {
            return None;
        }
        Some(total)
    };
    Some(ContentRange { start, end, total })
}

fn expect_content_range(
    header: Option<&str>,
    offset: u64,
    end: u64,
    request: &str,
) -> Result<ContentRange> {
    let actual = header.unwrap_or("<missing>");
    let content_range = parse_content_range(header).ok_or_else(|| {
        Error::Http(format!(
            "missing or malformed Content-Range {actual:?} for range {request}"
        ))
    })?;
    if content_range.start != offset || content_range.end != end {
        return Err(Error::Http(format!(
            "Content-Range {actual:?} does not match requested range {request}"
        )));
    }
    Ok(content_range)
}

fn validate_content_length(value: Option<&str>, expected: u64, request: &str) -> Result<()> {
    if let Some(value) = value {
        let actual = parse_decimal(value.trim()).ok_or_else(|| {
            Error::Http(format!(
                "invalid Content-Length {value:?} for range {request}"
            ))
        })?;
        if actual != expected {
            return Err(Error::Http(format!(
                "Content-Length {actual} does not match requested range length {expected} for {request}"
            )));
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct MemorySource {
    data: Vec<u8>,
}

impl MemorySource {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }
}

impl DiscSource for MemorySource {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        let start = offset as usize;
        if start + buf.len() > self.data.len() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "read past end of memory source",
            )
            .into());
        }
        buf.copy_from_slice(&self.data[start..start + buf.len()]);
        Ok(())
    }

    fn len(&self) -> u64 {
        self.data.len() as u64
    }
}

#[cfg(test)]
mod http_tests;
