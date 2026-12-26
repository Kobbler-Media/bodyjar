//! Tests [`JarFile`] on archives built here from the layout in APPNOTE.txt, independently of the
//! reader.

use std::sync::Arc;

use bdj_disc::{Error, JarFile, MemorySource};

/// Written separately from the reader's CRC-32 so that both cannot share a mistake.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn put_u16(b: &mut Vec<u8>, v: u16) {
    b.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_le_bytes());
}

fn deflate(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    {
        let mut w = flate2::write::DeflateEncoder::new(&mut out, flate2::Compression::new(9));
        w.write_all(data).unwrap();
    }
    out.shrink_to_fit();
    out
}

struct ZipBuilder {
    /// Name, uncompressed data and method (0 stored, 8 deflated).
    files: Vec<(String, Vec<u8>, u16)>,
    comment: Vec<u8>,
}

impl ZipBuilder {
    fn new() -> Self {
        Self {
            files: Vec::new(),
            comment: Vec::new(),
        }
    }

    fn stored(mut self, name: &str, data: &[u8]) -> Self {
        self.files.push((name.to_string(), data.to_vec(), 0));
        self
    }

    fn deflated(mut self, name: &str, data: &[u8]) -> Self {
        self.files.push((name.to_string(), data.to_vec(), 8));
        self
    }

    fn with_comment(mut self, comment: &str) -> Self {
        self.comment = comment.as_bytes().to_vec();
        self
    }

    fn build(self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data, method) in &self.files {
            let comp = if *method == 8 { deflate(data) } else { data.clone() };
            let local_at = out.len() as u32;
            // Local file header.
            put_u32(&mut out, 0x0403_4b50);
            put_u16(&mut out, 20); // version needed
            put_u16(&mut out, 0x0800); // flags: UTF-8 names
            put_u16(&mut out, *method);
            put_u16(&mut out, 0); // mod time
            put_u16(&mut out, 0); // mod date
            put_u32(&mut out, crc32(data));
            put_u32(&mut out, comp.len() as u32);
            put_u32(&mut out, data.len() as u32);
            put_u16(&mut out, name.len() as u16);
            put_u16(&mut out, 0); // extra len
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&comp);
            // Central directory record.
            put_u32(&mut central, 0x0201_4b50);
            put_u16(&mut central, 20); // version made by
            put_u16(&mut central, 20); // version needed
            put_u16(&mut central, 0x0800); // flags
            put_u16(&mut central, *method);
            put_u16(&mut central, 0); // mod time
            put_u16(&mut central, 0); // mod date
            put_u32(&mut central, crc32(data));
            put_u32(&mut central, comp.len() as u32);
            put_u32(&mut central, data.len() as u32);
            put_u16(&mut central, name.len() as u16);
            put_u16(&mut central, 0); // extra
            put_u16(&mut central, 0); // comment
            put_u16(&mut central, 0); // disk number
            put_u16(&mut central, 0); // internal attrs
            put_u32(&mut central, 0); // external attrs
            put_u32(&mut central, local_at);
            central.extend_from_slice(name.as_bytes());
        }
        let cd_at = out.len() as u32; // central directory offset
        out.extend_from_slice(&central);
        // End of central directory record.
        put_u32(&mut out, 0x0605_4b50);
        put_u16(&mut out, 0); // disk number
        put_u16(&mut out, 0); // cd start disk
        put_u16(&mut out, self.files.len() as u16);
        put_u16(&mut out, self.files.len() as u16);
        put_u32(&mut out, central.len() as u32);
        put_u32(&mut out, cd_at);
        put_u16(&mut out, self.comment.len() as u16);
        out.extend_from_slice(&self.comment);
        out
    }
}

fn open(bytes: Vec<u8>) -> bdj_disc::Result<JarFile> {
    JarFile::open(Arc::new(MemorySource::new(bytes)))
}

/// A repeating pattern, so that it compresses to a few bytes.
fn class_data() -> Vec<u8> {
    [0xca_u8, 0xfe, 0xba, 0xbe].repeat(1024)
}

fn payload_data() -> Vec<u8> {
    b"the quick brown fox jumps over the lazy dog".repeat(64)
}

fn sample() -> Vec<u8> {
    ZipBuilder::new()
        .stored("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\n")
        .stored("title/", b"")
        .deflated("title/HelloXlet.class", &class_data())
        .deflated("data/payload.bin", &payload_data())
        .build()
}

#[test]
fn reads_stored_and_deflated_entries() {
    let jar = open(sample()).expect("open synthetic jar");
    let names: Vec<&str> = jar.entries().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "META-INF/MANIFEST.MF",
            "title/",
            "title/HelloXlet.class",
            "data/payload.bin"
        ]
    );
    let manifest = jar.find("META-INF/MANIFEST.MF").expect("manifest entry");
    assert_eq!(manifest.method, 0);
    assert_eq!(jar.read("META-INF/MANIFEST.MF").unwrap(), b"Manifest-Version: 1.0\n");
    let class = jar.find("title/HelloXlet.class").expect("class entry");
    assert_eq!(class.method, 8);
    assert_eq!(class.uncompressed_size, class_data().len() as u64);
    let data = jar.read("title/HelloXlet.class").expect("read class");
    assert_eq!(data, class_data());
    assert!(class.compressed_size < 128);
    assert_eq!(jar.read("data/payload.bin").unwrap(), payload_data());
    assert!(jar.find("title/").unwrap().is_dir());
    assert!(jar.find("nope.txt").is_none());
    let missing = jar.read("nope.txt");
    assert!(matches!(missing, Err(Error::NotFound(_))), "{missing:?}");
}

#[test]
fn opens_with_trailing_comment() {
    let bytes = ZipBuilder::new()
        .stored("a.txt", b"hello")
        .with_comment("made by bdj-disc tests")
        .build();
    let jar = open(bytes).expect("open with comment");
    assert_eq!(jar.read("a.txt").unwrap(), b"hello");
}

#[test]
fn empty_jar_opens_with_zero_entries() {
    let bytes = ZipBuilder::new().build();
    let jar = open(bytes.clone()).expect("empty jar");
    assert_eq!(jar.entries().count(), 0);
    let mut padded = vec![0xCD; 97];
    padded.extend_from_slice(&bytes);
    let jar = JarFile::open_at(Arc::new(MemorySource::new(padded)), 97)
        .expect("empty jar at base 97");
    assert_eq!(jar.entries().count(), 0);
}

#[test]
fn lying_stored_sizes_are_rejected() {
    let mut bytes = sample();
    let name = b"META-INF/MANIFEST.MF";
    // The sample has no comment, so the EOCD record is the last 22 bytes.
    let eocd_at = bytes.len() - 22;
    let cd_offset = u32::from_le_bytes(bytes[eocd_at + 16..eocd_at + 20].try_into().unwrap()) as usize;
    let mut p = cd_offset;
    let mut patched = false;
    while p + 46 <= bytes.len() {
        if u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap()) != 0x0201_4b50 {
            break;
        }
        let nlen = u16::from_le_bytes(bytes[p + 28..p + 30].try_into().unwrap()) as usize;
        if bytes[p + 46..p + 46 + nlen] == *name {
            // Method at +10, compressed size at +20.
            let method = u16::from_le_bytes(bytes[p + 10..p + 12].try_into().unwrap());
            if method == 0 {
                let comp = u32::from_le_bytes(bytes[p + 20..p + 24].try_into().unwrap());
                bytes[p + 20..p + 24].copy_from_slice(&(comp + 1).to_le_bytes());
                patched = true;
            }
        }
        p += 46 + nlen + u16::from_le_bytes(bytes[p + 30..p + 32].try_into().unwrap()) as usize
            + u16::from_le_bytes(bytes[p + 32..p + 34].try_into().unwrap()) as usize;
    }
    assert!(patched, "no stored manifest central record found");
    let jar = open(bytes).expect("open");
    expect_err("lying stored sizes", jar.read("META-INF/MANIFEST.MF"));
}

#[test]
fn opens_with_fake_eocd_signature_inside_comment() {
    let bytes = ZipBuilder::new()
        .stored("a.txt", b"hello")
        .with_comment("xxPK\x05\x06yy")
        .build();
    let jar = open(bytes).expect("fake EOCD in comment must be skipped");
    assert_eq!(jar.read("a.txt").unwrap(), b"hello");
}

#[test]
fn opens_embedded_at_an_offset() {
    let mut bytes = vec![0xAB; 100];
    bytes.extend_from_slice(&sample());
    let jar = JarFile::open_at(Arc::new(MemorySource::new(bytes)), 100)
        .expect("open at offset");
    assert_eq!(jar.read("data/payload.bin").unwrap(), payload_data());
    expect_err(
        "offset past end",
        JarFile::open_at(Arc::new(MemorySource::new(vec![0; 10])), 100),
    );
}

fn expect_err<T>(what: &str, res: bdj_disc::Result<T>) {
    match res {
        Ok(_) => panic!("{what}: expected Err, got Ok"),
        Err(e) => assert!(!e.to_string().is_empty(), "{what}: empty error"),
    }
}

#[test]
fn wrong_magic_is_rejected() {
    expect_err("garbage", open(vec![0u8; 4096]));
    let mut bytes = sample();
    let eocd_at = bytes.len() - 22; // no comment follows it
    bytes[eocd_at] ^= 0xff;
    expect_err("broken eocd signature", open(bytes));
    expect_err("short", open(b"PK".to_vec()));
}

#[test]
fn truncated_central_directory_is_rejected() {
    let full = sample();
    // This also cuts off the EOCD record.
    let eocd_at = full.len() - 22;
    let truncated = full[..eocd_at - 10].to_vec();
    expect_err("truncated cd", open(truncated));
    let mut lying = full.clone();
    lying[eocd_at + 12..eocd_at + 16].copy_from_slice(&u32::MAX.to_le_bytes());
    expect_err("lying cd size", open(lying));
    let mut more = full.clone();
    more[eocd_at + 8..eocd_at + 10].copy_from_slice(&9999u16.to_le_bytes());
    more[eocd_at + 10..eocd_at + 12].copy_from_slice(&9999u16.to_le_bytes());
    expect_err("entry count too high", open(more));
}

#[test]
fn bad_crc_is_rejected() {
    let mut bytes = sample();
    // The first match is the first central directory record.
    let sig = 0x0201_4b50u32.to_le_bytes();
    let at = bytes
        .windows(4)
        .position(|w| w == sig)
        .expect("central record present");
    bytes[at + 16..at + 20].iter_mut().for_each(|b| *b ^= 0xff);
    let jar = open(bytes).expect("open still works (cd is structurally fine)");
    expect_err("corrupt crc", jar.read("META-INF/MANIFEST.MF"));
}

#[test]
fn flipped_compressed_byte_is_rejected() {
    // The first match is the name in the local header, which the data follows.
    let mut bytes = sample();
    let name_at = bytes
        .windows(b"data/payload.bin".len())
        .position(|w| w == b"data/payload.bin")
        .expect("payload name present");
    let data_start = name_at + b"data/payload.bin".len(); // no extra field
    bytes[data_start] ^= 0x01;
    let jar = open(bytes).expect("open");
    // Either the decoder or the CRC check fails.
    expect_err("corrupt compressed data", jar.read("data/payload.bin"));
}

#[test]
fn zip_bomb_guards() {
    // A declared size above the limit is rejected before decoding.
    let mut bytes = sample();
    let sig = 0x0201_4b50u32.to_le_bytes();
    // The third central directory record is `title/HelloXlet.class`.
    let third = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, w)| *w == sig)
        .nth(2)
        .map(|(at, _)| at)
        .expect("three central records");
    bytes[third + 24..third + 28].copy_from_slice(&(100u32 << 20).to_le_bytes());
    let jar = open(bytes).expect("open with lying size");
    expect_err("declared size over cap", jar.read("title/HelloXlet.class"));

    // A stream that expands beyond its declared size is stopped.
    let big = vec![7u8; 1 << 20];
    let mut bytes = ZipBuilder::new().deflated("bomb.bin", &big).build();
    let at = bytes.windows(4).position(|w| w == &sig[..]).unwrap();
    bytes[at + 24..at + 28].copy_from_slice(&16u32.to_le_bytes());
    let jar = open(bytes).expect("open");
    expect_err("expansion past declared", jar.read("bomb.bin"));
}

#[test]
fn zip64_markers_are_rejected_clearly() {
    let mut bytes = sample();
    let eocd_at = bytes.len() - 22;
    bytes[eocd_at + 16..eocd_at + 20].copy_from_slice(&u32::MAX.to_le_bytes());
    let err = match open(bytes) {
        Ok(_) => panic!("zip64 offset must be rejected"),
        Err(e) => e,
    };
    assert!(
        err.to_string().contains("ZIP64"),
        "error should name ZIP64, got: {err}"
    );
}

#[test]
fn encrypted_entry_is_rejected() {
    let mut bytes = sample();
    let sig = 0x0403_4b50u32.to_le_bytes();
    let at = bytes.windows(4).position(|w| w == sig).unwrap();
    bytes[at + 6..at + 8].copy_from_slice(&1u16.to_le_bytes()); // flag bit 0: encrypted
    let jar = open(bytes).expect("open");
    expect_err("encrypted entry", jar.read("META-INF/MANIFEST.MF"));
}

#[test]
fn unknown_method_is_rejected() {
    // The method in the central directory counts, even when the local header disagrees.
    let mut bytes = sample();
    let sig = 0x0201_4b50u32.to_le_bytes();
    let at = bytes.windows(4).position(|w| w == sig).unwrap();
    bytes[at + 10..at + 12].copy_from_slice(&12u16.to_le_bytes());
    let jar = open(bytes).expect("open");
    expect_err("method 12", jar.read("META-INF/MANIFEST.MF"));
}

/// xorshift64*, with a fixed seed so that failures repeat.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
fn mutation_fuzz_never_panics() {
    let base = sample();
    let mut rng = Rng(0x5EED);
    for i in 0..3000 {
        let mut bytes = base.clone();
        for _ in 0..1 + rng.below(8) {
            let at = rng.below(bytes.len());
            if rng.next() & 1 == 0 {
                bytes[at] ^= 1 << rng.below(8);
            } else {
                bytes[at] = rng.next() as u8;
            }
        }
        if let Ok(jar) = open(bytes.clone()) {
            let entries = jar.entries().cloned().collect::<Vec<_>>();
            for e in &entries {
                let _ = jar.read_entry(e);
            }
            for name in [
                "META-INF/MANIFEST.MF",
                "title/HelloXlet.class",
                "data/payload.bin",
            ] {
                let _ = jar.read(name);
            }
        }
        if i % 500 == 0 {
            eprintln!("fuzz iteration {i}");
        }
    }
}