//! Reads JAR (ZIP) archives with stored and deflated entries. Encryption and ZIP64 are not
//! supported.
//!
//! Archives are untrusted: every offset and size is checked before it is used.

use std::io::Read;
use std::sync::Arc;

use flate2::read::DeflateDecoder;

use crate::error::{Error, Result};
use crate::files::DiscFiles;
use crate::source::{DiscSource, MemorySource};

const SIG_EOCD: u32 = 0x0605_4b50; // "PK\x05\x06" end of central directory
const SIG_EOCD64_LOCATOR: u32 = 0x0706_4b50; // "PK\x06\x07" ZIP64 locator
const SIG_CENTRAL: u32 = 0x0201_4b50; // "PK\x01\x02" central directory entry
const SIG_LOCAL: u32 = 0x0403_4b50; // "PK\x03\x04" local file header

/// The record can be followed by a comment of up to 65535 bytes.
const EOCD_MAX_SCAN: usize = 22 + 65_535;

const CENTRAL_FIXED: usize = 46;
const LOCAL_FIXED: usize = 30;
const EOCD_FIXED: usize = 22;

/// Largest uncompressed entry size accepted, as a guard against zip bombs.
pub const MAX_UNCOMPRESSED: u64 = 64 * 1024 * 1024;

const METHOD_STORED: u16 = 0;
const METHOD_DEFLATED: u16 = 8;

#[derive(Debug, Clone)]
pub struct JarEntry {
    /// Invalid UTF-8 is replaced.
    pub name: String,
    /// Compression method: 0 is stored, 8 is deflated. Others cannot be read.
    pub method: u16,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    /// CRC-32 of the uncompressed data.
    pub crc32: u32,
    /// Offset of the local header from the archive's start.
    local_offset: u64,
}

impl JarEntry {
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }
}

/// An open JAR. Its directory is read once, its entries on demand.
///
/// ```no_run
/// # use std::sync::Arc;
/// # use std::path::Path;
/// # use bdj_disc::{JarFile, LocalDiscSource, UdfImage};
/// # fn main() -> bdj_disc::Result<()> {
/// // From a disc image:
/// let udf = UdfImage::open(Arc::new(LocalDiscSource::open(Path::new("disc.iso"))?))?;
/// let jar = JarFile::from_disc(&udf, "/BDMV/JAR/00001.jar")?;
/// let class_bytes = jar.read("title/SomeXlet.class")?;
/// // Or from a standalone .jar file:
/// let _jar2 = JarFile::open(Arc::new(LocalDiscSource::open(Path::new("app.jar"))?))?;
/// # Ok(())
/// # }
/// ```
pub struct JarFile {
    source: Arc<dyn DiscSource>,
    /// Where the archive starts in `source`.
    base: u64,
    /// Where the archive ends in `source`, exclusive.
    end: u64,
    entries: Vec<JarEntry>,
}

fn u16le(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// CRC-32 as used by ZIP. JARs are small enough that a lookup table is not needed.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

/// Fails instead of truncating on 32-bit targets.
fn as_usize(v: u64, what: &str) -> Result<usize> {
    usize::try_from(v)
        .map_err(|_| Error::format(format!("{what} does not fit in usize")))
}

impl JarFile {
    /// Opens an archive that fills all of `source`.
    pub fn open(source: Arc<dyn DiscSource>) -> Result<Self> {
        Self::open_at(source, 0)
    }

    /// Opens an archive that starts at `offset` and runs to the end of `source`.
    pub fn open_at(source: Arc<dyn DiscSource>, offset: u64) -> Result<Self> {
        let len = source.len();
        if offset >= len {
            return Err(Error::format("archive starts past the end of the source"));
        }
        let eocd = find_eocd(&*source, offset, len)?;
        let end = eocd.at + EOCD_FIXED as u64 + eocd.comment_len;
        let entries = parse_central_directory(&*source, offset, &eocd)?;
        Ok(Self {
            source,
            base: offset,
            end,
            entries,
        })
    }

    /// Opens a JAR on a disc, such as `/BDMV/JAR/00001.jar`. The whole file is read into memory.
    pub fn from_disc(files: &dyn DiscFiles, path: &str) -> Result<Self> {
        let bytes = files.read(path)?;
        Self::open(Arc::new(MemorySource::new(bytes)))
    }

    /// In archive order.
    pub fn entries(&self) -> impl Iterator<Item = &JarEntry> {
        self.entries.iter()
    }

    /// The entry with this exact name.
    pub fn find(&self, name: &str) -> Option<&JarEntry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Reads an entry by name and checks its CRC-32.
    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let entry = self
            .find(name)
            .ok_or_else(|| Error::NotFound(name.to_string()))?;
        self.read_entry(entry)
    }

    /// Reads an entry and checks its CRC-32.
    pub fn read_entry(&self, entry: &JarEntry) -> Result<Vec<u8>> {
        if entry.uncompressed_size > MAX_UNCOMPRESSED {
            return Err(Error::format(format!(
                "entry {} declares {} uncompressed bytes, over the {}-byte limit",
                entry.name, entry.uncompressed_size, MAX_UNCOMPRESSED
            )));
        }
        if entry.method != METHOD_STORED && entry.method != METHOD_DEFLATED {
            return Err(Error::format(format!(
                "entry {} uses unsupported compression method {}",
                entry.name, entry.method
            )));
        }
        if entry.method == METHOD_STORED && entry.compressed_size != entry.uncompressed_size {
            return Err(Error::format(format!(
                "entry {} is stored but declares compressed size {} != uncompressed size {}",
                entry.name, entry.compressed_size, entry.uncompressed_size
            )));
        }
        let (data_at, comp) = self.compressed_range(entry)?;
        let mut buf = vec![0u8; comp];
        self.source
            .read_at(data_at, &mut buf)
            .map_err(|e| Error::format(format!("entry {}: {e}", entry.name)))?;
        let out = match entry.method {
            METHOD_STORED => buf,
            _ => {
                // One byte over the declared size is enough to notice an entry that expands too
                // far.
                let cap = entry.uncompressed_size + 1;
                let mut decoder = DeflateDecoder::new(&buf[..]).take(cap);
                let mut out = Vec::new();
                decoder
                    .read_to_end(&mut out)
                    .map_err(|e| Error::format(format!("entry {}: deflate: {e}", entry.name)))?;
                if out.len() as u64 > entry.uncompressed_size {
                    return Err(Error::format(format!(
                        "entry {} expanded past its declared size",
                        entry.name
                    )));
                }
                out
            }
        };
        if crc32(&out) != entry.crc32 {
            return Err(Error::format(format!(
                "entry {}: CRC-32 mismatch (corrupt or tampered JAR)",
                entry.name
            )));
        }
        Ok(out)
    }

    /// The absolute offset and size of an entry's compressed data. The local header is needed
    /// because its name and extra lengths can differ from the central directory's; the sizes come
    /// from the latter.
    fn compressed_range(&self, entry: &JarEntry) -> Result<(u64, usize)> {
        let header_at = entry
            .local_offset
            .checked_add(self.base)
            .ok_or_else(|| Error::format(format!("entry {} offset overflows", entry.name)))?;
        let header_end = match header_at.checked_add(LOCAL_FIXED as u64) {
            Some(header_end) => header_end,
            None => {
                return Err(Error::format(format!(
                    "entry {} offset overflows",
                    entry.name
                )));
            }
        };
        if header_end > self.end {
            return Err(Error::format(format!(
                "entry {} local header lies outside the archive",
                entry.name
            )));
        }
        let mut hdr = vec![0u8; LOCAL_FIXED];
        self.source
            .read_at(header_at, &mut hdr)
            .map_err(|e| Error::format(format!("entry {}: local header: {e}", entry.name)))?;
        if u32le(&hdr, 0) != Some(SIG_LOCAL) {
            return Err(Error::format(format!(
                "entry {}: bad local file header signature",
                entry.name
            )));
        }
        let flags = u16le(&hdr, 6).unwrap_or(0);
        if flags & 1 != 0 {
            return Err(Error::format(format!(
                "entry {} is encrypted, which this reader does not support",
                entry.name
            )));
        }
        let local_name = u16le(&hdr, 26).unwrap_or(0) as u64;
        let local_extra = u16le(&hdr, 28).unwrap_or(0) as u64;
        let data_at = entry
            .local_offset
            .checked_add(self.base)
            .and_then(|v| v.checked_add(LOCAL_FIXED as u64))
            .and_then(|v| v.checked_add(local_name))
            .and_then(|v| v.checked_add(local_extra))
            .ok_or_else(|| Error::format(format!("entry {} offset overflows", entry.name)))?;
        let data_end = data_at
            .checked_add(entry.compressed_size)
            .ok_or_else(|| Error::format(format!("entry {} size overflows", entry.name)))?;
        if data_end > self.end {
            return Err(Error::format(format!(
                "entry {} data range lies outside the archive",
                entry.name
            )));
        }
        Ok((
            data_at,
            as_usize(entry.compressed_size, "compressed size")?,
        ))
    }
}

struct Eocd {
    at: u64,
    entries: u32,
    cd_size: u32,
    cd_offset: u32,
    comment_len: u64,
}

/// Finds the end of central directory record by searching backwards.
fn find_eocd(source: &dyn DiscSource, base: u64, len: u64) -> Result<Eocd> {
    let span = len - base;
    let win = as_usize(span.min(EOCD_MAX_SCAN as u64), "archive span")?;
    let start = len - win as u64;
    let mut buf = vec![0u8; win];
    source
        .read_at(start, &mut buf)
        .map_err(|e| Error::format(format!("reading end-of-archive: {e}")))?;
    // A comment can contain the signature, so a match that fails the check below is skipped.
    let pat = SIG_EOCD.to_le_bytes();
    let mut pos = buf.windows(4).rposition(|w| w == pat);
    loop {
        let Some(p) = pos else {
            return Err(Error::format(
                "no valid end-of-central-directory record (not a JAR/ZIP?)",
            ));
        };
        let at = p as u64;
        // The record and its comment must end exactly at the end of the source.
        if at + EOCD_FIXED as u64 <= win as u64 {
            let comment_len = u16le(&buf, p + 20).unwrap_or(0) as u64;
            if at + EOCD_FIXED as u64 + comment_len == win as u64 {
                if at >= 20 && u32le(&buf, p - 20) == Some(SIG_EOCD64_LOCATOR) {
                    return Err(Error::format(
                        "ZIP64 archive: entries/offsets past 4 GiB are not supported",
                    ));
                }
                let entries = u16le(&buf, p + 10).unwrap_or(0) as u32;
                let cd_size = u32le(&buf, p + 12).unwrap_or(0);
                let cd_offset = u32le(&buf, p + 16).unwrap_or(0);
                // These values mean that the real ones are in a ZIP64 record.
                if entries == u32::from(u16::MAX) || cd_size == u32::MAX || cd_offset == u32::MAX {
                    return Err(Error::format(
                        "ZIP64 archive: entries/offsets past 4 GiB are not supported",
                    ));
                }
                return Ok(Eocd {
                    at: start + at,
                    entries,
                    cd_size,
                    cd_offset,
                    comment_len,
                });
            }
        }
        pos = buf[..p].windows(4).rposition(|w| w == pat);
    }
}

fn parse_central_directory(
    source: &dyn DiscSource,
    base: u64,
    eocd: &Eocd,
) -> Result<Vec<JarEntry>> {
    let cd_start = base
        .checked_add(u64::from(eocd.cd_offset))
        .ok_or_else(|| Error::format("central directory offset overflows"))?;
    let cd_end = cd_start
        .checked_add(u64::from(eocd.cd_size))
        .ok_or_else(|| Error::format("central directory size overflows"))?;
    if cd_end > eocd.at || cd_start < base {
        return Err(Error::format(
            "central directory lies outside the archive extent",
        ));
    }
    let cd_size = as_usize(cd_end - cd_start, "central directory size")?;
    let mut buf = vec![0u8; cd_size];
    source
        .read_at(cd_start, &mut buf)
        .map_err(|e| Error::format(format!("reading central directory: {e}")))?;

    let mut entries = Vec::new();
    let mut at = 0usize;
    for i in 0..eocd.entries as usize {
        let rec = buf
            .get(at..at + CENTRAL_FIXED)
            .ok_or_else(|| {
                Error::format(format!("central directory truncated at entry {i}"))
            })?;
        if u32le(rec, 0) != Some(SIG_CENTRAL) {
            return Err(Error::format(format!(
                "bad central directory signature at entry {i}"
            )));
        }
        let method = u16le(rec, 10).unwrap_or(0);
        let crc = u32le(rec, 16).unwrap_or(0);
        let comp = u32le(rec, 20).unwrap_or(0);
        let uncomp = u32le(rec, 24).unwrap_or(0);
        let name_len = u16le(rec, 28).unwrap_or(0) as usize;
        let extra_len = u16le(rec, 30).unwrap_or(0) as usize;
        let comment_len = u16le(rec, 32).unwrap_or(0) as usize;
        let local_offset = u32le(rec, 42).unwrap_or(0);
        let rec_end = at
            .checked_add(CENTRAL_FIXED)
            .and_then(|v| v.checked_add(name_len))
            .and_then(|v| v.checked_add(extra_len))
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| Error::format("central directory entry length overflows"))?;
        let rec = buf
            .get(at..rec_end)
            .ok_or_else(|| {
                Error::format(format!("central directory entry {i} runs past the directory"))
            })?;
        let name = String::from_utf8_lossy(&rec[CENTRAL_FIXED..CENTRAL_FIXED + name_len])
            .into_owned();
        // The offset and sizes are checked when the entry is read.
        entries.push(JarEntry {
            name,
            method,
            compressed_size: u64::from(comp),
            uncompressed_size: u64::from(uncomp),
            crc32: crc,
            local_offset: u64::from(local_offset),
        });
        at = rec_end;
    }
    Ok(entries)
}