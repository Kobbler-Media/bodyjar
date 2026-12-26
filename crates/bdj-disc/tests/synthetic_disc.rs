//! End-to-end tests over the smallest UDF image the reader accepts, with a small `BDMV` tree on it,
//! read from memory, a file and HTTP.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use bdj_disc::bdmv::{ObjectRef, PlaybackType, TitleAccess, TitleKind};
use bdj_disc::bits::BitWriter;
use bdj_disc::{
    Bdmv, DiscFiles, DiscSource, Error, FolderFiles, HttpRangeSource, LocalDiscSource, MemorySource, UdfImage,
};

const SECTOR: usize = 2048;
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

/// A file identifier descriptor (tag 257) that points at the file entry in `block`.
/// `characteristics`: 0 file, 2 directory, 8 parent.
fn fid(characteristics: u8, name: &str, block: u32) -> Vec<u8> {
    let mut name_bytes = Vec::with_capacity(name.len() + 1);
    name_bytes.push(8u8); // 8-bit characters
    name_bytes.extend_from_slice(name.as_bytes());
    let name_len = name_bytes.len() as u8;
    let size = 38 + name_len as usize;
    let padded = (size + 3) & !3;
    let mut out = vec![0u8; padded];
    put_u16(&mut out, 0, 257); // tag: file identifier descriptor
    put_u16(&mut out, 16, 1); // file version number
    out[18] = characteristics;
    out[19] = name_len; // includes the compression id byte
    put_u32(&mut out, 20, SECTOR as u32); // ICB extent length (unused)
    put_u32(&mut out, 24, block); // ICB block
    put_u16(&mut out, 28, 0); // ICB partition reference
    put_u16(&mut out, 36, 0); // length of implementation use
    out[38..38 + name_bytes.len()].copy_from_slice(&name_bytes);
    out
}

/// An extended file entry (tag 266) with the data embedded, or in one short extent at `block`.
fn file_entry(embedded: Option<&[u8]>, block: u32, size: u64, is_dir: bool) -> Vec<u8> {
    let mut out = vec![0u8; SECTOR];
    put_u16(&mut out, 0, 266); // tag: extended file entry
    out[27] = if is_dir { 4 } else { 0 }; // file type: directory / file
    put_u16(&mut out, 34, if embedded.is_some() { 3 } else { 0 }); // 3 = embedded, 0 = short descriptors
    put_u64(&mut out, 56, size); // data length
    match embedded {
        Some(data) => {
            put_u32(&mut out, 208, 0); // length of extended attributes
            put_u32(&mut out, 212, data.len() as u32);
            out[216..216 + data.len()].copy_from_slice(data);
        }
        None => {
            put_u32(&mut out, 208, 0);
            put_u32(&mut out, 212, 8); // one short allocation descriptor
            put_u32(&mut out, 216, size as u32); // in bytes, not blocks
            put_u32(&mut out, 220, block); // extent location
        }
    }
    out
}

/// An extended file entry (tag 266) with one long allocation descriptor.
fn long_ad_entry(block: u32, size: u64) -> Vec<u8> {
    let mut out = vec![0u8; SECTOR];
    put_u16(&mut out, 0, 266); // tag: extended file entry
    put_u16(&mut out, 34, 1); // long descriptors
    put_u64(&mut out, 56, size); // data length
    put_u32(&mut out, 208, 0); // length of extended attributes
    put_u32(&mut out, 212, 16); // one 16-byte descriptor
    put_u32(&mut out, 216, size as u32); // in bytes, not blocks
    put_u32(&mut out, 220, block); // extent location
    put_u16(&mut out, 224, 0); // partition reference
    out
}

/// An extended file entry (tag 266) with two short extents, given as `(block, length in bytes)`.
fn two_extent_entry(e1: (u32, u32), e2: (u32, u32), size: u64) -> Vec<u8> {
    let mut out = vec![0u8; SECTOR];
    put_u16(&mut out, 0, 266);
    put_u64(&mut out, 56, size); // data length
    put_u32(&mut out, 208, 0);
    put_u32(&mut out, 212, 16); // two 8-byte descriptors
    put_u32(&mut out, 216, e1.1); // extent 1 length
    put_u32(&mut out, 220, e1.0); // extent 1 location
    put_u32(&mut out, 224, e2.1); // extent 2 length
    put_u32(&mut out, 228, e2.0); // extent 2 location
    out
}

/// An extended file entry (tag 266) whose only descriptor is indirect: it points at a block of
/// descriptors, not at data.
fn indirect_ad_entry(target_block: u32, size: u64) -> Vec<u8> {
    let mut out = vec![0u8; SECTOR];
    put_u16(&mut out, 0, 266);
    put_u64(&mut out, 56, size); // data length
    put_u16(&mut out, 34, 0); // short descriptors
    put_u32(&mut out, 208, 0);
    put_u32(&mut out, 212, 8); // one 8-byte descriptor
    put_u32(&mut out, 216, (3u32 << 30) | 2048); // type 3 = indirect
    put_u32(&mut out, 220, target_block);
    out
}

fn short_ad(len: u32, block: u32) -> Vec<u8> {
    let mut ad = vec![0u8; 8];
    put_u32(&mut ad, 0, len);
    put_u32(&mut ad, 4, block);
    ad
}

/// The block an indirect descriptor points at: list length at +20, descriptors from +24.
fn ad_list_block(ad_bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; SECTOR];
    put_u32(&mut out, 20, ad_bytes.len() as u32);
    out[24..24 + ad_bytes.len()].copy_from_slice(ad_bytes);
    out
}

/// Two titles: HDMV with movie object 1, and BD-J with `00001`.
fn index_bdmv() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x494E_4458, 32); // "INDX"
    w.write(0x3032_3030, 32); // version "0200"
    w.write(78, 32); // offset of the index table
    w.write(0, 32); // no extension data
    w.skip(24 * 8); // app info starts at byte 40

    // App info.
    w.write(34, 32);
    w.skip(1);
    w.write(0, 1); // 2D output
    w.write(1, 1); // movie objects exist
    w.skip(1);
    w.write(1, 4); // SDR
    w.write(6, 4); // 1080p
    w.write(2, 4); // 24 fps
    for i in 0..32u32 {
        w.write(0xA0 + i, 8);
    }
    w.align(); // lands on byte 78

    w.write(50, 32); // length of the rest
    // First play: HDMV, movie object 1.
    w.write(1, 2);
    w.skip(30);
    w.write(0, 2);
    w.skip(14);
    w.write(1, 16);
    w.skip(32);
    // Top menu: HDMV, movie object 0.
    w.write(1, 2);
    w.skip(30);
    w.write(0, 2);
    w.skip(14);
    w.write(0, 16);
    w.skip(32);
    w.write(2, 16);
    // Title 1: HDMV, movie object 1.
    w.write(1, 2);
    w.write(0, 2);
    w.skip(28);
    w.write(0, 2);
    w.skip(14);
    w.write(1, 16);
    w.skip(32);
    // Title 2: BD-J, `00001`.
    w.write(2, 2);
    w.write(0, 2);
    w.skip(28);
    w.write(2, 2);
    w.skip(14);
    w.write_string("00001", 5);
    w.skip(8);
    w.into_vec()
}

/// Object 0 has one command, object 1 has none.
fn movie_object_bdmv() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x4D4F_424A, 32); // "MOBJ"
    w.write(0x3032_3030, 32); // version "0200"
    w.write(0, 32); // no extension data
    w.skip(28 * 8); // the object area starts at byte 40
    w.write(22, 32); // length of the object area
    w.skip(32);
    w.write(2, 16); // two objects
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

/// One autostart app and one playlist, with access to all files.
fn bdjo_00001() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x4244_4A4F, 32); // "BDJO"
    w.write(0x3032_3030, 32); // version "0200"
    w.skip(8 * 40); // address table

    w.skip(32); // length
    w.write_string("*****", 5); // no default font
    w.write(1, 4); // initial HAVi config id
    w.write(1, 1); // menu call allowed
    w.write(0, 1);
    w.skip(34);

    // App cache.
    w.skip(32); // length
    w.write(1, 8); // num items
    w.skip(8);
    w.write(1, 8); // type: JAR file
    w.write_string("00001", 5);
    w.write_string("*.*", 3); // always cached
    w.skip(24);

    // Accessible playlists: `00800`, played automatically.
    w.skip(32); // length
    w.write(1, 11);
    w.write(0, 1);
    w.write(1, 1);
    w.skip(19);
    w.write_string("00800", 5);
    w.skip(8);

    // Application management table.
    w.skip(32); // length
    w.write(1, 8);
    w.skip(8);
    w.write(1, 8); // control code: autostart
    w.write(1, 4); // app type: BD-J app
    w.skip(4);
    w.write(0x001C, 32); // org id: industry standard
    w.write(42, 16); // app id
    w.skip(80); // descriptor tag + length
    w.write(1, 4); // one profile
    w.skip(12);
    w.write(2, 16); // BD-J profile 2.0
    w.write(1, 8); // major
    w.write(0, 8); // minor
    w.write(0, 8); // micro
    w.skip(8);
    w.write(3, 8); // priority
    w.write(0, 2); // binding: primary
    w.write(0, 2); // visibility: visible
    w.skip(4);
    // Application names: 12 bytes. Padding follows only an odd length here, unlike in the strings
    // below.
    w.write(12, 16);
    w.write_string("eng", 3);
    w.write(8, 8);
    w.write_string("Test App", 8);
    // Icon locator: 5 bytes, no padding.
    w.write(5, 8);
    w.write_string("icon1", 5);
    w.write(0, 16); // icon flags
    // Base directory: 5 bytes, no padding.
    w.write(5, 8);
    w.write_string("00001", 5);
    // Class path extension: empty, one padding byte.
    w.write(0, 8);
    w.skip(8);
    // Initial class: 4 bytes, one padding byte.
    w.write(4, 8);
    w.write_string("Test", 4);
    w.skip(8);
    // Parameters: 4 bytes, one padding byte.
    w.write(4, 8);
    w.write(3, 8);
    w.write_string("a=1", 3);
    w.skip(8);

    // Key interest: play and stop.
    w.write(1, 1);
    w.write(1, 1);
    w.write(0, 9);
    w.skip(21);

    // File access: `.` is the whole disc.
    w.write(1, 16);
    w.write_string(".", 1);
    w.into_vec()
}

/// Blocks inside the partition; the sector is `PART` plus the block.
///
/// | blk | content                                    |
/// |-----|--------------------------------------------|
/// | 0   | file set descriptor (root to blk 1)        |
/// | 1   | root directory (embedded: TEST, BDMV)      |
/// | 2   | /TEST directory (embedded: HI.TXT, ...)    |
/// | 3   | HI.TXT data ("hello udf\n")                |
/// | 4   | HI.TXT file entry (short AD to blk 3)      |
/// | 5   | /BDMV directory (embedded)                 |
/// | 6   | index.bdmv file entry (to blk 9)           |
/// | 7   | MovieObject.bdmv file entry (to blk 10)    |
/// | 8   | /BDMV/BDJO directory (embedded)            |
/// | 9   | index.bdmv data                            |
/// | 10  | MovieObject.bdmv data                      |
/// | 11  | 00001.bdjo file entry (to blk 12)          |
/// | 12  | 00001.bdjo data                            |
/// | 13  | LONGAD.TXT data ("long ad\n")              |
/// | 14  | LONGAD.TXT file entry (long AD to blk 13)  |
/// | 15  | MULTI.TXT data, part 1 ("aaaa")            |
/// | 16  | MULTI.TXT data, part 2 ("bbbb")            |
/// | 17  | MULTI.TXT file entry (2 short ADs)         |
/// | 18  | INDIRECT.TXT data ("indirect\n")           |
/// | 19  | INDIRECT.TXT AD list (indirect target)     |
/// | 20  | INDIRECT.TXT file entry (indirect to 19)   |
const N_BLOCKS: u32 = 21;

fn build_image() -> Vec<u8> {
    let hi_txt = b"hello udf\n";
    let longad_txt = b"long ad\n";
    let multi_txt = b"aaaabbbb";
    let indirect_txt = b"indirect\n";
    let index = index_bdmv();
    let mobj = movie_object_bdmv();
    let bdjo = bdjo_00001();

    let root_fid: Vec<u8> = [
        fid(8, "", 1), // parent
        fid(2, "TEST", 2),
        fid(2, "BDMV", 5),
    ]
    .concat();
    let test_fid: Vec<u8> = [
        fid(8, "", 2),
        fid(0, "HI.TXT", 4),
        fid(0, "LONGAD.TXT", 14),
        fid(0, "MULTI.TXT", 17),
        fid(0, "INDIRECT.TXT", 20),
    ]
    .concat();
    let bdmv_fid: Vec<u8> = [
        fid(8, "", 5),
        fid(0, "index.bdmv", 6),
        fid(0, "MovieObject.bdmv", 7),
        fid(2, "BDJO", 8),
    ]
    .concat();
    let jar_fid: Vec<u8> = [fid(8, "", 8), fid(0, "00001.bdjo", 11)].concat();

    let mut sectors: Vec<Vec<u8>> = vec![vec![0; SECTOR]; (PART + N_BLOCKS) as usize];

    // Anchor volume descriptor pointer.
    {
        let s = &mut sectors[256];
        put_u16(s, 0, 2);
        put_u32(s, 16, 3 * SECTOR as u32); // main VDS extent length
        put_u32(s, 20, 257); // main VDS location
    }
    // Partition descriptor.
    {
        let s = &mut sectors[257];
        put_u16(s, 0, 5);
        put_u16(s, 22, 0); // partition number
        put_u32(s, 188, PART); // starting location
        put_u32(s, 192, N_BLOCKS); // partition length
    }
    // Logical volume descriptor.
    {
        let s = &mut sectors[258];
        put_u16(s, 0, 6);
        s[84..93].copy_from_slice(b"\x08MY_LABEL");
        s[211] = 9;
        put_u32(s, 212, SECTOR as u32); // logical block size
        // Location of the file set descriptor: partition 0, block 0.
        put_u32(s, 248, SECTOR as u32);
        put_u32(s, 252, 0);
        put_u16(s, 256, 0);
        put_u32(s, 264, 6); // partition map table length
        put_u32(s, 268, 1); // one partition map
        // Type 1 (physical) partition map.
        s[440] = 1; // map type
        s[441] = 6; // map length
        put_u16(s, 444, 0); // partition reference
    }
    // Terminating descriptor.
    sectors[259][0..2].copy_from_slice(&8u16.to_le_bytes());

    // File set descriptor.
    {
        let s = &mut sectors[PART as usize];
        put_u16(s, 0, 256);
        put_u32(s, 400, SECTOR as u32); // root ICB extent length
        put_u32(s, 404, 1); // root ICB block
        put_u16(s, 408, 0); // root ICB partition
    }
    sectors[(PART + 1) as usize] = file_entry(Some(&root_fid), 0, root_fid.len() as u64, true);
    sectors[(PART + 2) as usize] = file_entry(Some(&test_fid), 0, test_fid.len() as u64, true);
    sectors[(PART + 5) as usize] = file_entry(Some(&bdmv_fid), 0, bdmv_fid.len() as u64, true);
    sectors[(PART + 8) as usize] = file_entry(Some(&jar_fid), 0, jar_fid.len() as u64, true);
    sectors[(PART + 3) as usize][..hi_txt.len()].copy_from_slice(hi_txt);
    sectors[(PART + 4) as usize] = file_entry(None, 3, hi_txt.len() as u64, false);
    sectors[(PART + 13) as usize][..longad_txt.len()].copy_from_slice(longad_txt);
    sectors[(PART + 14) as usize] = long_ad_entry(13, longad_txt.len() as u64);
    sectors[(PART + 15) as usize][..4].copy_from_slice(&multi_txt[..4]);
    sectors[(PART + 16) as usize][..4].copy_from_slice(&multi_txt[4..]);
    sectors[(PART + 17) as usize] = two_extent_entry((15, 4), (16, 4), multi_txt.len() as u64);
    sectors[(PART + 18) as usize][..indirect_txt.len()].copy_from_slice(indirect_txt);
    let ad_list = short_ad(indirect_txt.len() as u32, 18);
    sectors[(PART + 19) as usize] = ad_list_block(&ad_list);
    sectors[(PART + 20) as usize] = indirect_ad_entry(19, indirect_txt.len() as u64);
    sectors[(PART + 6) as usize] = file_entry(None, 9, index.len() as u64, false);
    sectors[(PART + 7) as usize] = file_entry(None, 10, mobj.len() as u64, false);
    sectors[(PART + 11) as usize] = file_entry(None, 12, bdjo.len() as u64, false);
    sectors[(PART + 9) as usize][..index.len()].copy_from_slice(&index);
    sectors[(PART + 10) as usize][..mobj.len()].copy_from_slice(&mobj);
    sectors[(PART + 12) as usize][..bdjo.len()].copy_from_slice(&bdjo);

    sectors.concat()
}

fn open_synthetic() -> UdfImage {
    UdfImage::open(Arc::new(MemorySource::new(build_image()))).expect("open synthetic image")
}

#[test]
fn lists_root_and_subdirectories() {
    let udf = open_synthetic();
    let root = udf.list("/").unwrap();
    let names: Vec<&str> = root.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"TEST"), "root: {names:?}");
    assert!(names.contains(&"BDMV"), "root: {names:?}");
    let test = udf.list("/TEST").unwrap();
    assert_eq!(test.len(), 4);
    let names: Vec<&str> = test.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"HI.TXT") && names.contains(&"LONGAD.TXT"), "{names:?}");
    assert_eq!(test[0].name, "HI.TXT");
    assert_eq!(test[0].size, 10);
    assert!(!test[0].is_dir);
    let bdjo = udf.list("/BDMV/BDJO").unwrap();
    assert_eq!(bdjo[0].name, "00001.bdjo");
}

#[test]
fn reads_files() {
    let udf = open_synthetic();
    assert_eq!(udf.read("/TEST/HI.TXT").unwrap(), b"hello udf\n");
    let index = udf.read("/BDMV/index.bdmv").unwrap();
    assert_eq!(index, index_bdmv());
    assert_eq!(&udf.read_prefix("/BDMV/index.bdmv", 4).unwrap(), b"INDX");
}

#[test]
fn reads_long_ad_file() {
    let udf = open_synthetic();
    assert_eq!(udf.read("/TEST/LONGAD.TXT").unwrap(), b"long ad\n");
    assert_eq!(udf.read_prefix("/TEST/LONGAD.TXT", 5).unwrap(), b"long ");
}

#[test]
fn read_prefix_spans_multiple_extents() {
    let udf = open_synthetic();
    assert_eq!(udf.read("/TEST/MULTI.TXT").unwrap(), b"aaaabbbb");
    assert_eq!(udf.read_prefix("/TEST/MULTI.TXT", 4).unwrap(), b"aaaa");
    assert_eq!(udf.read_prefix("/TEST/MULTI.TXT", 6).unwrap(), b"aaaabb");
    assert_eq!(udf.read_prefix("/TEST/MULTI.TXT", 100).unwrap(), b"aaaabbbb");
}

#[test]
fn reads_file_through_indirect_ad() {
    let udf = open_synthetic();
    assert_eq!(udf.read("/TEST/INDIRECT.TXT").unwrap(), b"indirect\n");
    assert_eq!(udf.read_prefix("/TEST/INDIRECT.TXT", 4).unwrap(), b"indi");
}

#[test]
fn reads_long_ads_through_an_indirect_ad() {
    let mut image = build_image();
    let entry = (PART + 14) as usize * SECTOR;
    put_u32(&mut image, entry + 216, (3 << 30) | SECTOR as u32);
    put_u32(&mut image, entry + 220, N_BLOCKS);
    let mut long_ad = short_ad(8, 13);
    long_ad.resize(16, 0);
    image.extend(ad_list_block(&long_ad));
    let udf = UdfImage::open(Arc::new(MemorySource::new(image))).unwrap();
    assert_eq!(udf.read("/TEST/LONGAD.TXT").unwrap(), b"long ad\n");
}

#[test]
fn the_volume_label_is_read() {
    assert_eq!(open_synthetic().volume_id(), "MY_LABEL");
}

#[test]
fn opened_files_read_at_any_offset() {
    let udf = open_synthetic();
    let file = udf.open_file("/TEST/MULTI.TXT").unwrap();
    assert_eq!(file.len(), 8);
    for (offset, expected) in [(0, &b"aaaabbbb"[..]), (2, b"aabb"), (4, b"b"), (7, b"b"), (8, b"")] {
        let mut buf = vec![0; expected.len()];
        file.read_at(offset, &mut buf).unwrap();
        assert_eq!(buf, expected, "offset {offset}");
    }
    assert!(file.read_at(7, &mut [0; 2]).is_err());
    assert!(udf.open_file("/TEST").is_err());
}

#[test]
fn an_extracted_folder_reads_like_the_image() {
    let udf = open_synthetic();
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("folder-disc");
    std::fs::create_dir_all(root.join("BDMV")).unwrap();
    std::fs::write(root.join("BDMV/INDEX.BDM"), b"decoy").unwrap();
    std::fs::write(root.join("BDMV/Index.bdmv"), index_bdmv()).unwrap();
    let folder = FolderFiles::open(&root).unwrap();
    for files in [&udf as &dyn DiscFiles, &folder] {
        assert_eq!(files.read("/BDMV/index.bdmv").unwrap(), index_bdmv());
        assert_eq!(files.open("/BDMV/index.bdmv").unwrap().len(), index_bdmv().len() as u64);
        assert!(matches!(files.read("/BDMV/nope"), Err(Error::NotFound(_))));
        assert!(matches!(files.read("/BDMV/../secret"), Err(Error::NotFound(_))));
        assert!(files.list("/").unwrap().iter().any(|e| e.is_dir && e.name == "BDMV"));
        assert!(Bdmv::new(files).index().is_ok());
    }
    assert!(FolderFiles::open(&root.join("BDMV")).is_err(), "no BDMV directory inside");
}

#[test]
fn malformed_partition_maps_are_rejected() {
    // Patches sector 258, the logical volume descriptor, whose partition map table starts at +440.
    fn build_patched(patch: impl FnOnce(&mut [u8])) -> bdj_disc::Result<UdfImage> {
        let mut image = build_image();
        patch(&mut image[258 * SECTOR..259 * SECTOR]);
        UdfImage::open(Arc::new(MemorySource::new(image)))
    }
    fn expect_format_err(what: &str, res: bdj_disc::Result<UdfImage>) -> Error {
        match res {
            Err(e @ Error::Format(_)) => e,
            Ok(_) => panic!("{what}: expected a format error, got Ok"),
            Err(other) => panic!("{what}: expected format error, got {other:?}"),
        }
    }

    let err = expect_format_err("zero-length map", build_patched(|lvd| lvd[441] = 0));
    assert!(err.to_string().contains("zero length"), "{err}");

    let err = expect_format_err("overlong map", build_patched(|lvd| put_u32(lvd, 264, 4)));
    assert!(err.to_string().contains("past the volume descriptor"), "{err}");

    // Eight maps of 198 bytes and one of 20 put the tenth at byte 2044: its header fits in the
    // sector, its body does not.
    let err = expect_format_err(
        "out-of-sector walk",
        build_patched(|lvd| {
            put_u32(lvd, 264, 0xFFFF); // more than the sector holds
            put_u32(lvd, 268, 10); // ten maps
            for k in 0..8u32 {
                let at = 440 + 198 * k as usize;
                lvd[at] = 1; // type 1
                lvd[at + 1] = 198;
            }
            lvd[2024] = 1; // ninth map, at 440 + 8 * 198
            lvd[2025] = 20;
            lvd[2044] = 1; // tenth map
            lvd[2045] = 2;
        }),
    );
    assert!(err.to_string().contains("past the volume descriptor"), "{err}");
}

#[test]
fn missing_path_is_not_found() {
    let udf = open_synthetic();
    let err = udf.read("/NOPE/HI.TXT").unwrap_err();
    assert!(matches!(err, Error::NotFound(_)), "{err:?}");
    assert!(udf.list("/TEST/HI.TXT").is_err()); // not a directory
}

#[test]
fn garbage_image_is_rejected() {
    // Large enough to have a sector 256, but without an anchor descriptor.
    let result = UdfImage::open(Arc::new(MemorySource::new(vec![0; 600 * SECTOR])));
    match result {
        Err(Error::Format(_)) => {}
        Ok(_) => panic!("expected format error, got Ok"),
        Err(other) => panic!("expected format error, got {other:?}"),
    }
}

#[test]
fn local_source_roundtrip() {
    let dir = std::env::temp_dir().join("bdj-disc-synthetic");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("synthetic.iso");
    std::fs::write(&path, build_image()).unwrap();
    let udf = UdfImage::open(Arc::new(LocalDiscSource::open(&path).unwrap())).unwrap();
    assert_eq!(udf.read("/TEST/HI.TXT").unwrap(), b"hello udf\n");
    std::fs::remove_file(&path).ok();
}

fn spawn_range_server(data: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut head = [0u8; 8192];
            let n = match stream.read(&mut head) {
                Ok(n) if n > 0 => n,
                _ => continue,
            };
            let req = String::from_utf8_lossy(&head[..n]).to_string();
            let range = req
                .lines()
                .find_map(|l| {
                    let lower = l.to_ascii_lowercase();
                    lower
                        .strip_prefix("range: bytes=")
                        .map(|r| r.trim().to_string())
                })
                .filter(|r| r.contains('-'));
            let (status, content_range, body): (&str, Option<String>, Vec<u8>) = match range {
                Some(r) => {
                    let (a, b) = r.split_once('-').unwrap();
                    let start: u64 = a.parse().unwrap_or(0);
                    let end = b
                        .parse::<u64>()
                        .map(|e| e.min(data.len() as u64 - 1))
                        .unwrap_or(data.len() as u64 - 1);
                    if start > end {
                        ("416 Range Not Satisfiable", None, vec![])
                    } else {
                        (
                            "206 Partial Content",
                            Some(format!("bytes {start}-{end}/{}", data.len())),
                            data[start as usize..=end as usize].to_vec(),
                        )
                    }
                }
                None => ("200 OK", None, data.clone()),
            };
            let mut resp = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n", body.len());
            if let Some(cr) = &content_range {
                resp.push_str(&format!("Content-Range: {cr}\r\n"));
            }
            resp.push_str("Connection: close\r\n\r\n");
            let _ = stream.write_all(resp.as_bytes()).and_then(|_| stream.write_all(&body));
            let _ = stream.flush();
        }
    });
    format!("http://{addr}/disc.iso")
}

#[test]
fn http_range_source_reads_the_image() {
    let url = spawn_range_server(build_image());
    let source = HttpRangeSource::new(&url).unwrap();
    assert_eq!(source.len(), build_image().len() as u64);
    let udf = UdfImage::open(Arc::new(source)).unwrap();
    assert_eq!(udf.read("/TEST/HI.TXT").unwrap(), b"hello udf\n");
    assert_eq!(udf.read("/BDMV/index.bdmv").unwrap(), index_bdmv());
}

#[test]
fn parses_index_and_titles() {
    let udf = open_synthetic();
    let bdmv = Bdmv::new(&udf);
    let index = bdmv.index().unwrap();
    assert_eq!(index.version, 0x3032_3030); // "0200"
    assert_eq!(index.index_start, 78);
    assert!(index.app_info.content_exist_flag);
    assert_eq!(index.app_info.video_format, 6); // 1080p
    assert_eq!(index.app_info.frame_rate, 2); // 24 fps
    assert_eq!(index.app_info.user_data[0], 0xA0);
    assert!(matches!(
        &index.first_play.object,
        ObjectRef::Hdmv(h) if h.object_id == 1
    ));

    let set = bdmv.titles().unwrap();
    assert_eq!(set.titles.len(), 2);
    assert_eq!(set.titles[0].access, TitleAccess::default());
    assert!(matches!(
        set.titles[0].kind,
        TitleKind::Hdmv {
            playback_type: PlaybackType::Movie,
            object_id: 1
        }
    ));
    assert!(matches!(
        &set.titles[1].kind,
        TitleKind::Bdj {
            playback_type: PlaybackType::Movie,
            bdjo_name,
        } if bdjo_name == "00001"
    ));
    assert_eq!(set.bdj_titles().count(), 1);
    assert_eq!(set.accessible().count(), 2);
}

#[test]
fn parses_movie_object() {
    let udf = open_synthetic();
    let mobj = Bdmv::new(&udf).movie_object().unwrap();
    assert_eq!(mobj.version, 0x3032_3030);
    assert_eq!(mobj.objects.len(), 2);
    assert!(mobj.objects[0].resume_intention_flag);
    assert_eq!(mobj.objects[0].commands.len(), 1);
    assert_eq!(mobj.objects[0].commands[0].dst, 0xDEAD_BEEF);
    assert_eq!(mobj.objects[0].commands[0].src, 0x1234);
    assert!(mobj.objects[1].commands.is_empty());
}

#[test]
fn parses_bdjo() {
    let udf = open_synthetic();
    let bdmv = Bdmv::new(&udf);
    let bdjo = bdmv.bdjo("00001").unwrap();
    assert_eq!(bdjo.version, 0x3032_3030);
    assert_eq!(bdjo.terminal_info.default_font, "*****");
    assert_eq!(bdjo.app_cache.len(), 1);
    assert_eq!(bdjo.app_cache[0].ref_to_name, "00001");
    assert_eq!(bdjo.accessible_playlists.playlists, ["00800"]);
    assert!(bdjo.accessible_playlists.autostart_first_playlist);
    assert_eq!(bdjo.apps.len(), 1);
    let app = &bdjo.apps[0];
    assert_eq!(app.control_code, 1); // autostart
    assert_eq!(app.org_id, 0x001C);
    assert_eq!(app.names[0].lang, "eng");
    assert_eq!(app.names[0].name, "Test App");
    assert_eq!(app.icon_locator, "icon1");
    assert_eq!(app.base_dir, "00001");
    assert_eq!(app.initial_class, "Test");
    assert_eq!(app.params, ["a=1"]);
    assert!(bdjo.key_interest.play);
    assert!(bdjo.key_interest.stop);
    assert!(!bdjo.key_interest.fast_forward);
    assert_eq!(bdjo.file_access_paths, ["."]);
    let profile = bdjo.highest_profile().unwrap();
    assert_eq!(profile.profile_number, 2);
    assert!(bdjo.autostart_app().is_some());

    let referenced = bdmv.referenced_bdjos().unwrap();
    assert_eq!(referenced.len(), 1);
    assert_eq!(referenced[0].apps[0].app_id, 42);
}

#[test]
fn bad_signature_is_rejected() {
    let mut data = index_bdmv();
    data[0] = b'X';
    assert!(bdj_disc::bdmv::IndexFile::parse(&data).is_err());
}

#[test]
fn empty_index_is_rejected() {
    // libbluray treats an index as empty when it has no titles and both first play and top menu are
    // HDMV id 0xffff.
    let mut data = index_bdmv();
    bdj_disc::bdmv::IndexFile::parse(&data).expect("baseline fixture parses");
    // First play id, top menu id and title count.
    data[88..90].fill(0xFF);
    data[100..102].fill(0xFF);
    data[106..108].fill(0x00);
    let err = bdj_disc::bdmv::IndexFile::parse(&data).expect_err("empty index must fail");
    assert!(err.to_string().contains("empty index"), "{err}");
}