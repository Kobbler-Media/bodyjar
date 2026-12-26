//! Read-only UDF (ECMA-167, UDF 1.5 to 2.6), as far as Blu-ray discs use it.

use std::sync::Arc;

use crate::error::{Error, Result};
use crate::source::{DiscSource, MemorySource, SECTOR_SIZE};

const SECTOR: usize = SECTOR_SIZE;

/// Limits how deep indirect allocation descriptors nest, since a damaged image can point one at
/// itself.
const MAX_AD_DEPTH: u32 = 32;

#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

/// An opened UDF image. Paths are absolute and matched without regard to ASCII case.
pub struct UdfImage {
    source: Arc<dyn DiscSource>,
    /// Indexed by partition reference number.
    maps: Vec<PartitionMap>,
    root: LongAd,
    volume_id: String,
}

#[derive(Debug)]
enum PartitionMap {
    /// Blocks are at `start + block`.
    Physical { start: u32 },
    /// A `*UDF Metadata Partition`: blocks are found through the metadata file's extents.
    Metadata { start: u32, extents: Vec<Extent> },
}

struct Node {
    is_dir: bool,
    size: u64,
    data: NodeData,
}

enum NodeData {
    Embedded(Vec<u8>),
    Extents { partition: u16, extents: Vec<Extent> },
}

#[derive(Debug, Clone, Copy)]
struct LongAd {
    block: u32,
    partition: u16,
}

#[derive(Debug, Clone, Copy)]
struct Extent {
    len: u32,
    block: u32,
    recorded: bool,
}

fn u16le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap_or_default())
}

fn u64le(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap_or_default())
}

fn tag_id(b: &[u8]) -> u16 {
    u16le(b, 0)
}

/// Reads the block at +4 and the partition reference at +8.
fn long_ad(b: &[u8], at: usize) -> LongAd {
    LongAd {
        block: u32le(b, at + 4),
        partition: u16le(b, at + 8),
    }
}

fn extent(len_and_type: u32, block: u32) -> Extent {
    Extent {
        len: len_and_type & 0x3FFF_FFFF,
        block,
        recorded: len_and_type >> 30 == 0,
    }
}

/// OSTA compressed Unicode (UDF 2.1.1): the first byte is 8 for 8-bit characters, 16 for UTF-16BE.
fn dstring(b: &[u8]) -> String {
    match b.first() {
        Some(8) => b[1..].iter().map(|&c| c as char).collect(),
        Some(16) => char::decode_utf16(
            b[1..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c)),
        )
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect(),
        _ => String::new(),
    }
}

impl UdfImage {
    /// Opens the image. Fails when it has no anchor descriptor at sector 256 or a partition map of
    /// an unknown type.
    pub fn open(source: Arc<dyn DiscSource>) -> Result<Self> {
        let mut image = Self {
            source: source.clone(),
            maps: Vec::new(),
            root: LongAd {
                block: 0,
                partition: 0,
            },
            volume_id: String::new(),
        };
        let avdp = image.sector(256)?;
        if tag_id(&avdp) != 2 {
            return Err(Error::format("no anchor volume descriptor at sector 256"));
        }
        let (vds_len, vds_at) = (u32le(&avdp, 16), u32le(&avdp, 20));
        if vds_len == 0 || !(vds_len as u64).is_multiple_of(SECTOR as u64) {
            return Err(Error::format("anchor volume descriptor: bad sequence length"));
        }
        let mut partitions = Vec::new();
        let mut lvd = None;
        for i in 0..u64::from(vds_len) / SECTOR as u64 {
            let d = image.sector(u64::from(vds_at) + i)?;
            match tag_id(&d) {
                // Partition descriptor: number at +22, starting location at +188.
                5 => partitions.push((u16le(&d, 22), u32le(&d, 188))),
                6 => lvd = Some(d),
                // Terminating descriptor.
                8 => break,
                _ => {}
            }
        }
        let lvd = lvd.ok_or_else(|| Error::format("no logical volume descriptor"))?;
        if u32le(&lvd, 212) != SECTOR as u32 {
            return Err(Error::format("logical block size is not 2048"));
        }
        // A 128-byte field whose last byte is the length of what it holds.
        let volume_id = &lvd[84..212];
        image.volume_id = dstring(&volume_id[..usize::from(volume_id[127]).min(127)]);
        let fsd_at = long_ad(&lvd, 248);
        let start_of = |number: u16| {
            partitions
                .iter()
                .find(|(n, _)| *n == number)
                .map(|(_, start)| *start)
                .ok_or_else(|| Error::format("partition map names a missing partition"))
        };
        // The declared table length at +264 bounds the walk, and so does the sector. A zero-length
        // map would never advance it.
        let map_count = u32le(&lvd, 268) as usize;
        let table_len = u32le(&lvd, 264) as usize;
        let end = 440usize.saturating_add(table_len).min(SECTOR);
        let mut at = 440;
        let mut metadata_files = Vec::new();
        for _ in 0..map_count {
            if at + 2 > end {
                return Err(Error::format("partition map runs past the volume descriptor"));
            }
            let (kind, len) = (lvd[at], lvd[at + 1] as usize);
            if len == 0 {
                return Err(Error::format("partition map with zero length"));
            }
            match kind {
                // Physical partition: partition number at +4.
                1 => {
                    if at + 6 > end {
                        return Err(Error::format("partition map runs past the volume descriptor"));
                    }
                    image.maps.push(PartitionMap::Physical {
                        start: start_of(u16le(&lvd, at + 4))?,
                    });
                }
                // Metadata partition: partition number at +38, block of the metadata file's entry
                // at +40.
                2 => {
                    if at + 44 > end {
                        return Err(Error::format("partition map runs past the volume descriptor"));
                    }
                    if !lvd[at + 5..at + 28].starts_with(b"*UDF Metadata Partition") {
                        return Err(Error::format("unsupported partition map"));
                    }
                    let number = u16le(&lvd, at + 38);
                    let start = start_of(number)?;
                    // The file entry's block and extents count from the start of the physical
                    // partition.
                    metadata_files.push((image.maps.len(), number, start, u32le(&lvd, at + 40)));
                    image.maps.push(PartitionMap::Metadata {
                        start,
                        extents: Vec::new(),
                    });
                }
                _ => return Err(Error::format("unsupported partition map")),
            }
            at += len;
        }
        for (index, number, start, file_block) in metadata_files {
            let entry = image.sector(u64::from(start) + u64::from(file_block))?;
            let NodeData::Extents { extents, .. } = image.parse_entry(&entry, number)?.data else {
                return Err(Error::format("embedded metadata file"));
            };
            image.maps[index] = PartitionMap::Metadata { start, extents };
        }
        let fsd = image.block(fsd_at.partition, fsd_at.block)?;
        if tag_id(&fsd) != 256 {
            return Err(Error::format("no file set descriptor"));
        }
        image.root = long_ad(&fsd, 400);
        Ok(image)
    }

    pub fn volume_id(&self) -> &str {
        &self.volume_id
    }

    pub fn source(&self) -> &Arc<dyn DiscSource> {
        &self.source
    }

    pub fn list(&self, dir: &str) -> Result<Vec<DirEntry>> {
        let node = self.resolve(dir)?;
        if !node.is_dir {
            return Err(Error::NotFound(dir.to_string()));
        }
        self.dir_entries(&node)?
            .into_iter()
            .map(|e| {
                let node = self.node(e.icb)?;
                Ok(DirEntry {
                    name: e.name,
                    size: node.size,
                    is_dir: node.is_dir,
                })
            })
            .collect()
    }

    pub fn open_file(&self, path: &str) -> Result<UdfFile> {
        let node = self.resolve(path)?;
        if node.is_dir {
            return Err(Error::NotFound(path.to_string()));
        }
        let (partition, extents) = match node.data {
            NodeData::Embedded(mut data) => {
                data.truncate(node.size as usize);
                return Ok(UdfFile::embedded(data));
            }
            NodeData::Extents { partition, extents } => (partition, extents),
        };
        let mut pieces = Vec::with_capacity(extents.len());
        let mut start = 0;
        for e in extents {
            let image_offset = match e.recorded {
                true => Some(self.sector_of(partition, e.block)? * SECTOR as u64),
                false => None,
            };
            pieces.push(Piece { start, image_offset });
            start += u64::from(e.len);
        }
        if start < node.size {
            return Err(Error::format("file extents are shorter than the file"));
        }
        Ok(UdfFile {
            source: self.source.clone(),
            size: node.size,
            pieces,
        })
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let node = self.resolve(path)?;
        if node.is_dir {
            return Err(Error::NotFound(path.to_string()));
        }
        self.contents(&node)
    }

    /// Reads the first `len` bytes of a file, or all of it when it is shorter.
    pub fn read_prefix(&self, path: &str, len: usize) -> Result<Vec<u8>> {
        let node = self.resolve(path)?;
        let want = len.min(node.size as usize);
        match &node.data {
            NodeData::Embedded(data) => Ok(data[..want.min(data.len())].to_vec()),
            NodeData::Extents { partition, extents } => {
                if extents.is_empty() {
                    return Err(Error::format("file without extents"));
                }
                let mut out = Vec::with_capacity(want);
                for e in extents {
                    if out.len() >= want || e.len == 0 {
                        break;
                    }
                    let chunk = want.min(out.len() + e.len as usize) - out.len();
                    if !e.recorded {
                        out.resize(out.len() + chunk, 0);
                        continue;
                    }
                    let mut buf = vec![0; chunk];
                    self.source.read_at(
                        self.sector_of(*partition, e.block)? * SECTOR as u64,
                        &mut buf,
                    )?;
                    out.extend_from_slice(&buf);
                }
                Ok(out)
            }
        }
    }

    /// Matches names without regard to ASCII case, since files on discs are often referred to in
    /// the wrong case.
    fn resolve(&self, path: &str) -> Result<Node> {
        let mut node = self.node(self.root)?;
        for part in path.split('/').filter(|p| !p.is_empty()) {
            let entry = self
                .dir_entries(&node)?
                .into_iter()
                .find(|e| e.name.eq_ignore_ascii_case(part))
                .ok_or_else(|| Error::NotFound(path.to_string()))?;
            node = self.node(entry.icb)?;
        }
        Ok(node)
    }

    fn dir_entries(&self, dir: &Node) -> Result<Vec<EntryRef>> {
        let data = self.contents(dir)?;
        let mut entries = Vec::new();
        let mut at = 0;
        while at + 38 <= data.len() {
            if tag_id(&data[at..]) != 257 {
                return Err(Error::format("bad file identifier descriptor"));
            }
            let characteristics = data[at + 18];
            let name_len = data[at + 19] as usize;
            let icb = long_ad(&data, at + 20);
            let impl_len = u16le(&data, at + 36) as usize;
            let name_at = at + 38 + impl_len;
            at += (38 + impl_len + name_len + 3) & !3;
            let (deleted, parent) = (characteristics & 4 != 0, characteristics & 8 != 0);
            if deleted || parent || name_at + name_len > data.len() {
                continue;
            }
            entries.push(EntryRef {
                name: dstring(&data[name_at..name_at + name_len]),
                icb,
            });
        }
        Ok(entries)
    }

    fn node(&self, icb: LongAd) -> Result<Node> {
        let entry = self.block(icb.partition, icb.block)?;
        self.parse_entry(&entry, icb.partition)
    }

    /// Parses a file entry (tag 261) or an extended file entry (tag 266).
    fn parse_entry(&self, b: &[u8], partition: u16) -> Result<Node> {
        let (ea_len_at, header) = match tag_id(b) {
            261 => (168, 176),
            266 => (208, 216),
            _ => return Err(Error::format("bad file entry")),
        };
        let size = u64le(b, 56);
        let ad_start = header + u32le(b, ea_len_at) as usize;
        let ad_len = u32le(b, ea_len_at + 4) as usize;
        let ads = b
            .get(ad_start..ad_start + ad_len)
            .ok_or_else(|| Error::format("file entry overruns its block"))?;
        let is_dir = b[27] == 4;
        let data = match u16le(b, 34) & 7 {
            // Short allocation descriptors.
            0 => NodeData::Extents {
                partition,
                extents: self.short_ads(ads, partition, 0)?,
            },
            // Long allocation descriptors, each with its own partition reference.
            1 => {
                let mut extents = Vec::new();
                let mut part = partition;
                self.long_ads(ads, &mut part, &mut extents, 0)?;
                NodeData::Extents {
                    partition: part,
                    extents,
                }
            }
            // The data is in the entry itself.
            3 => NodeData::Embedded(ads.to_vec()),
            _ => return Err(Error::format("unsupported allocation descriptor type")),
        };
        Ok(Node { is_dir, size, data })
    }

    /// Decodes short allocation descriptors. One of type 3 points at a block that holds more
    /// descriptors.
    fn short_ads(&self, ads: &[u8], partition: u16, depth: u32) -> Result<Vec<Extent>> {
        if depth > MAX_AD_DEPTH {
            return Err(Error::format("indirect allocation extents nested too deeply"));
        }
        let mut extents = Vec::new();
        for ad in ads.as_chunks::<8>().0 {
            let raw = u32le(ad, 0);
            if raw & 0x3FFF_FFFF == 0 {
                break;
            }
            if raw >> 30 == 3 {
                let more = self.indirect_ads(partition, u32le(ad, 4))?;
                extents.extend(self.short_ads(&more, partition, depth + 1)?);
                break;
            }
            extents.push(extent(raw, u32le(ad, 4)));
        }
        Ok(extents)
    }

    /// Like [`Self::short_ads`] for long descriptors. `part` becomes the partition of the last
    /// extent; all extents of a file are assumed to share it.
    fn long_ads(&self, ads: &[u8], part: &mut u16, extents: &mut Vec<Extent>, depth: u32) -> Result<()> {
        if depth > MAX_AD_DEPTH {
            return Err(Error::format("indirect allocation extents nested too deeply"));
        }
        for ad in ads.as_chunks::<16>().0 {
            let raw = u32le(ad, 0);
            if raw & 0x3FFF_FFFF == 0 {
                break;
            }
            let at = long_ad(ad, 0);
            if raw >> 30 == 3 {
                let more = self.indirect_ads(at.partition, at.block)?;
                return self.long_ads(&more, part, extents, depth + 1);
            }
            *part = at.partition;
            extents.push(extent(raw, at.block));
        }
        Ok(())
    }

    fn indirect_ads(&self, partition: u16, block: u32) -> Result<Vec<u8>> {
        let next = self.block(partition, block)?;
        let len = u32le(&next, 20) as usize;
        next.get(24..24 + len)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| Error::format("bad allocation extent"))
    }

    fn contents(&self, node: &Node) -> Result<Vec<u8>> {
        let (partition, extents) = match &node.data {
            NodeData::Embedded(data) => {
                return Ok(data[..data.len().min(node.size as usize)].to_vec());
            }
            NodeData::Extents { partition, extents } => (*partition, extents),
        };
        let mut out = Vec::with_capacity(node.size.min(64 * 1024 * 1024) as usize);
        for e in extents {
            let want = (e.len as usize).min(node.size as usize - out.len());
            if !e.recorded {
                out.resize(out.len() + want, 0);
                continue;
            }
            let mut buf = vec![0; want];
            self.source.read_at(self.sector_of(partition, e.block)? * SECTOR as u64, &mut buf)?;
            out.extend_from_slice(&buf);
            if out.len() as u64 >= node.size {
                break;
            }
        }
        Ok(out)
    }

    fn sector_of(&self, partition: u16, block: u32) -> Result<u64> {
        match self
            .maps
            .get(partition as usize)
            .ok_or_else(|| Error::format("unknown partition"))?
        {
            PartitionMap::Physical { start } => Ok(u64::from(*start) + u64::from(block)),
            PartitionMap::Metadata { start, extents } => {
                let mut skip = u64::from(block);
                for e in extents {
                    let blocks = u64::from(e.len).div_ceil(SECTOR as u64);
                    if skip < blocks {
                        return Ok(u64::from(*start) + u64::from(e.block) + skip);
                    }
                    skip -= blocks;
                }
                Err(Error::format("block past the metadata file"))
            }
        }
    }

    fn block(&self, partition: u16, block: u32) -> Result<Vec<u8>> {
        self.sector(self.sector_of(partition, block)?)
    }

    fn sector(&self, n: u64) -> Result<Vec<u8>> {
        self.source.read_sector(n)
    }
}

struct EntryRef {
    name: String,
    icb: LongAd,
}

pub struct UdfFile {
    source: Arc<dyn DiscSource>,
    size: u64,
    pieces: Vec<Piece>,
}

/// One extent of an open file. `start` is its offset in the file; `image_offset` is `None` for an
/// unrecorded extent, which reads as zeros.
struct Piece {
    start: u64,
    image_offset: Option<u64>,
}

impl UdfFile {
    fn embedded(data: Vec<u8>) -> Self {
        Self {
            size: data.len() as u64,
            source: Arc::new(MemorySource::new(data)),
            pieces: vec![Piece { start: 0, image_offset: Some(0) }],
        }
    }
}

impl DiscSource for UdfFile {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        let end = offset.checked_add(buf.len() as u64);
        if end.is_none_or(|end| end > self.size) {
            return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
        }
        let mut index = self.pieces.partition_point(|p| p.start <= offset).saturating_sub(1);
        let mut done = 0;
        while done < buf.len() {
            let at = offset + done as u64;
            let piece = &self.pieces[index];
            let piece_end = self.pieces.get(index + 1).map_or(self.size, |p| p.start);
            let n = (piece_end - at).min((buf.len() - done) as u64) as usize;
            let part = &mut buf[done..done + n];
            match piece.image_offset {
                Some(image_offset) => self.source.read_at(image_offset + at - piece.start, part)?,
                None => part.fill(0),
            }
            done += n;
            index += 1;
        }
        Ok(())
    }

    fn len(&self) -> u64 {
        self.size
    }
}