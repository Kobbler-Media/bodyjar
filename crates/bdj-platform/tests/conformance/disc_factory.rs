//! Builds synthetic disc images: a small UDF file system with BDMV control files. Each file must
//! fit in one 2048-byte sector.
#![allow(dead_code)]

use bdj_disc::bits::BitWriter;
use bdj_disc::{Error, MemorySource, UdfImage};

const SECTOR: usize = 2048;
/// First sector of the partition. The anchor is at 256 and the volume descriptors at 257 to 259.
const PART: u32 = 260;

fn put_u16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_u64(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// File identifier descriptor (ECMA-167 tag 257).
fn fid(characteristics: u8, name: &str, block: u32) -> Vec<u8> {
    let mut name_bytes = Vec::with_capacity(name.len() + 1);
    name_bytes.push(8u8); // CS0 8-bit compression id
    name_bytes.extend_from_slice(name.as_bytes());
    let name_len = name_bytes.len() as u8;
    let size = 38 + name_len as usize;
    let padded = (size + 3) & !3;
    let mut out = vec![0u8; padded];
    put_u16(&mut out, 0, 257);
    put_u16(&mut out, 16, 1);
    out[18] = characteristics;
    out[19] = name_len;
    put_u32(&mut out, 20, SECTOR as u32);
    put_u32(&mut out, 24, block);
    put_u16(&mut out, 28, 0);
    put_u16(&mut out, 36, 0);
    out[38..38 + name_bytes.len()].copy_from_slice(&name_bytes);
    out
}

/// Extended file entry (ECMA-167 tag 266): an embedded directory or one extent.
fn file_entry(embedded: Option<&[u8]>, block: u32, size: u64, is_dir: bool) -> Vec<u8> {
    let mut out = vec![0u8; SECTOR];
    put_u16(&mut out, 0, 266);
    out[27] = if is_dir { 4 } else { 0 };
    put_u16(&mut out, 34, if embedded.is_some() { 3 } else { 0 });
    put_u64(&mut out, 56, size);
    match embedded {
        Some(data) => {
            put_u32(&mut out, 208, 0);
            put_u32(&mut out, 212, data.len() as u32);
            out[216..216 + data.len()].copy_from_slice(data);
        }
        None => {
            put_u32(&mut out, 208, 0);
            put_u32(&mut out, 212, 8);
            put_u32(&mut out, 216, size as u32);
            put_u32(&mut out, 220, block);
        }
    }
    out
}

#[derive(Debug, Clone, Copy)]
pub struct DiscProfileBits {
    /// ASCII version word: 0x3032_3030 is "0200".
    pub index_version: u32,
    /// Marks a 3D disc when the index version is 2.x.
    pub content_exist_flag: bool,
    /// Becomes PSR22 on a 3D disc.
    pub initial_output_mode: bool,
}

impl DiscProfileBits {
    /// The bits `playback/fixture_disc.rs` writes.
    pub fn fixture_disc() -> Self {
        DiscProfileBits {
            index_version: 0x3032_3030,
            content_exist_flag: true,
            initial_output_mode: false,
        }
    }

    /// Keeps the 2.0 default profile.
    pub fn standard_2_0() -> Self {
        DiscProfileBits {
            index_version: 0x3032_3030,
            content_exist_flag: false,
            initial_output_mode: false,
        }
    }

    pub fn three_d() -> Self {
        DiscProfileBits {
            index_version: 0x3032_3030,
            content_exist_flag: true,
            initial_output_mode: true,
        }
    }

    pub fn uhd() -> Self {
        DiscProfileBits {
            index_version: 0x3033_3030,
            content_exist_flag: true,
            initial_output_mode: false,
        }
    }
}

fn write_bdj_ref(w: &mut BitWriter, name: &str) {
    w.write(2, 2); // object type: BD-J
    w.skip(30);
    w.write(2, 2); // playback type: movie
    w.skip(14);
    w.write_string(name, 5);
    w.skip(8);
}

fn write_bdj_payload(w: &mut BitWriter, name: &str) {
    w.write(2, 2); // playback type: movie
    w.skip(14);
    w.write_string(name, 5);
    w.skip(8);
}

pub fn index_bytes_ex(bits: &DiscProfileBits, top: &str, first: &str, titles: &[&str]) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x494E_4458, 32); // "INDX"
    w.write(bits.index_version, 32);
    w.write(78, 32); // index table starts after the app-info record
    w.write(0, 32); // no extension data
    w.skip(24 * 8); // padding up to byte 40

    // libbluray's bit order: output preference first, then the content flag
    // (index_parse.c:170-171).
    w.write(34, 32);
    w.skip(1);
    w.write(u32::from(bits.initial_output_mode), 1);
    w.write(u32::from(bits.content_exist_flag), 1);
    w.skip(1);
    w.write(1, 4); // SDR
    w.write(6, 4); // 1080p
    w.write(2, 4); // 24 fps
    for i in 0..32u32 {
        w.write(0xA0 + i, 8);
    }
    w.align(); // lands on byte 78

    let index_at = w.len_bytes();
    w.write(0, 32); // index_len (patched)
    write_bdj_ref(&mut w, top);
    write_bdj_ref(&mut w, first);
    w.write(titles.len() as u32, 16);
    for t in titles {
        w.write(2, 2); // object type: BD-J
        w.write(0, 2); // access: permitted
        w.skip(28);
        write_bdj_payload(&mut w, t);
    }
    let mut bytes = w.into_vec();
    let index_len = (bytes.len() - index_at - 4) as u32;
    let at = index_at;
    bytes[at..at + 4].copy_from_slice(&index_len.to_be_bytes());
    bytes
}

pub fn movie_object_bytes() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x4D4F_424A, 32); // "MOBJ"
    w.write(0x3032_3030, 32); // "0200"
    w.write(0, 32); // no extension data
    w.skip(28 * 8);
    w.write(22, 32); // data length of the object area
    w.skip(32); // reserved
    w.write(2, 16); // two objects
    // Resume, menu call and title search flags, then one command.
    w.write(1, 1);
    w.write(1, 1);
    w.write(1, 1);
    w.skip(13);
    w.write(1, 16);
    w.write(2, 3); // operand_count
    w.write(1, 2); // group
    w.write(0, 3); // subgroup
    w.write(0, 1); // dst_is_value
    w.write(1, 1); // src_is_value
    w.skip(2);
    w.write(0, 4); // branch
    w.skip(4);
    w.write(0, 4); // compare
    w.skip(3);
    w.write(0, 5); // set
    w.write(0xDEAD_BEEF, 32); // dst
    w.write(0x1234, 32); // src
    w.write(0, 1);
    w.write(0, 1);
    w.write(0, 1);
    w.skip(13);
    w.write(0, 16);
    w.into_vec()
}

/// Every ancestor directory of a path. The root is the empty string.
fn dir_chain(path: &str) -> Vec<String> {
    let mut chain = vec![String::new()];
    if path.is_empty() {
        return chain;
    }
    let mut cur = String::new();
    for comp in path.split('/') {
        if !cur.is_empty() {
            cur.push('/');
        }
        cur.push_str(comp);
        chain.push(cur.clone());
    }
    chain
}

/// Paths are relative to the root, such as "BDMV/index.bdmv".
pub fn build_image(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    // Block 0 is the file set descriptor. The directories follow in sorted order, root first, then
    // a data block and an entry block for each file.
    let mut dirs: Vec<String> = vec![String::new()];
    for (path, _) in files {
        for d in dir_chain(path) {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
    dirs.sort();
    let mut dir_block: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut next = 1u32; // block 0 = FSD
    for d in &dirs {
        dir_block.insert(d.clone(), next);
        next += 1;
    }
    let mut file_fe: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut data_blocks: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    for (path, _) in files {
        data_blocks.insert(path.to_string(), next);
        next += 1;
        file_fe.insert(path.to_string(), next);
        next += 1;
    }
    let n_blocks = next;

    let mut sectors: Vec<Vec<u8>> = vec![vec![0; SECTOR]; (PART + n_blocks) as usize];

    // Anchor, pointing at three descriptors from sector 257.
    {
        let s = &mut sectors[256];
        put_u16(s, 0, 2);
        put_u32(s, 16, 3 * SECTOR as u32);
        put_u32(s, 20, 257);
    }
    // Partition descriptor.
    {
        let s = &mut sectors[257];
        put_u16(s, 0, 5);
        put_u16(s, 22, 0);
        put_u32(s, 188, PART);
        put_u32(s, 192, n_blocks);
    }
    // Logical volume descriptor: file set at partition block 0, one type-1 map.
    {
        let s = &mut sectors[258];
        put_u16(s, 0, 6);
        put_u32(s, 212, SECTOR as u32);
        put_u32(s, 248, SECTOR as u32);
        put_u32(s, 252, 0);
        put_u16(s, 256, 0);
        put_u32(s, 264, 6);
        put_u32(s, 268, 1);
        s[440] = 1;
        s[441] = 6;
        put_u16(s, 444, 0);
    }
    // Terminating descriptor.
    sectors[259][0..2].copy_from_slice(&8u16.to_le_bytes());

    // File set descriptor, pointing at the root entry in block 1.
    {
        let s = &mut sectors[PART as usize];
        put_u16(s, 0, 256);
        put_u32(s, 400, SECTOR as u32);
        put_u32(s, 404, 1);
        put_u16(s, 408, 0);
    }

    // File characteristics: 2 is a directory, 0 a file.
    for d in &dirs {
        let self_block = dir_block[d];
        let mut fids: Vec<u8> = fid(8, "", self_block);
        let mut children: Vec<(String, u8, u32)> = Vec::new();
        for (cd, cblock) in &dir_block {
            if cd != d && cd.starts_with(&if d.is_empty() { String::new() } else { format!("{d}/") })
                && cd.rsplit_once('/').map(|(p, _)| p == d).unwrap_or(d.is_empty() && cd.rsplit_once('/').is_none())
            {
                let name = cd.rsplit('/').next().unwrap_or(cd).to_string();
                children.push((name, 2, *cblock));
            }
        }
        for (path, fblock) in &file_fe {
            let parent = path.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_default();
            if &parent == d {
                let name = path.rsplit('/').next().unwrap().to_string();
                children.push((name, 0, *fblock));
            }
        }
        children.sort();
        for (name, chars, block) in children {
            fids.extend_from_slice(&fid(chars, &name, block));
        }
        sectors[(PART + self_block) as usize] =
            file_entry(Some(&fids), 0, fids.len() as u64, true);
    }

    for (path, bytes) in files {
        if bytes.len() > SECTOR {
            panic!(
                "conformance factory: {path} is {} bytes — past one extent \
                 (the checkpoint rule: multi-extent is a CHECKPOINT + REPORT)",
                bytes.len()
            );
        }
        let datablock = data_blocks[*path];
        let feblock = file_fe[*path];
        sectors[(PART + datablock) as usize][..bytes.len()].copy_from_slice(bytes);
        sectors[(PART + feblock) as usize] = file_entry(None, datablock, bytes.len() as u64, false);
    }

    sectors.concat()
}

pub fn open_image(image: &[u8]) -> bdj_disc::Result<UdfImage> {
    UdfImage::open(std::sync::Arc::new(MemorySource::new(image.to_vec())))
}

/// Owns the image that `Bdmv` borrows.
pub struct OpenImage(pub UdfImage);

impl OpenImage {
    pub fn bdmv(&self) -> bdj_disc::Bdmv<'_> {
        bdj_disc::Bdmv::new(&self.0)
    }
}

pub fn open_bdmv(image: &[u8]) -> bdj_disc::Result<OpenImage> {
    Ok(OpenImage(open_image(image)?))
}

pub fn describe(e: &Error) -> String {
    format!("{e}")
}