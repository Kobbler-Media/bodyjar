//! Runs a program in the VM over a synthetic disc and compares its output with the JDK's, byte for
//! byte.
//!
//! `acceptance/gen.sh` recorded `acceptance/reference-output.txt` by running the same class file on
//! JDK 27 with the same jar.

use std::sync::{Arc, Mutex};

use bdj_disc::MemorySource;
use bdj_vm::vfs::Vfs;
use bdj_vm::{Machine, MapClassLoader, Value};

/// The disc and `gen.sh` both serve these bytes.
const JAR_BYTES: &[u8] =
    include_bytes!("../../bdj-vm/tests/fixtures/jarbytes/00001.jar");

const MENU_XLET_CLASS: &[u8] = include_bytes!("acceptance/classes/acceptance/MenuXlet.class");

const REFERENCE_OUTPUT: &str = include_str!("acceptance/reference-output.txt");

// The disc has the BD-J files and, under /tmp, the path that the program reads on the JDK too.
//
// Block map, relative to PART:
//   0 FSD                       | 1 root dir (BDMV@2, tmp@8)
//   2 BDMV dir (index.bdmv@4, JAR@5)
//   3 index.bdmv data           | 4 index.bdmv FE
//   5 JAR dir                   | 6 00001.jar data | 7 00001.jar FE
//   8 tmp dir                   | 9 bodyjar-acceptance dir
//   10 tmp jar data             | 11 tmp jar FE

const SECTOR: usize = 2048;
const PART: u32 = 260;
const N_BLOCKS: u32 = 12;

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

/// An extended file entry (tag 266) with embedded directory data, or one short extent at `block`.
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

fn build_disc_image() -> Vec<u8> {
    let index = b"index data\n";
    let root_fid: Vec<u8> = [fid(8, "", 1), fid(2, "BDMV", 2), fid(2, "tmp", 8)].concat();
    let bdmv_fid: Vec<u8> =
        [fid(8, "", 2), fid(0, "index.bdmv", 4), fid(2, "JAR", 5)].concat();
    let jar_fid: Vec<u8> = [fid(8, "", 5), fid(0, "00001.jar", 7)].concat();
    let tmp_fid: Vec<u8> = [fid(8, "", 8), fid(2, "bodyjar-acceptance", 9)].concat();
    let key_fid: Vec<u8> = [fid(8, "", 9), fid(0, "00001.jar", 11)].concat();

    let mut sectors: Vec<Vec<u8>> = vec![vec![0; SECTOR]; (PART + N_BLOCKS) as usize];

    // Sector 256: AVDP; 257: PD; 258: LVD; 259: TD.
    sectors[256][0..2].copy_from_slice(&2u16.to_le_bytes());
    put_u32(&mut sectors[256], 16, 3 * SECTOR as u32);
    put_u32(&mut sectors[256], 20, 257);
    sectors[257][0..2].copy_from_slice(&5u16.to_le_bytes());
    put_u16(&mut sectors[257], 22, 0);
    put_u32(&mut sectors[257], 188, PART);
    put_u32(&mut sectors[257], 192, N_BLOCKS);
    sectors[258][0..2].copy_from_slice(&6u16.to_le_bytes());
    put_u32(&mut sectors[258], 212, SECTOR as u32);
    put_u32(&mut sectors[258], 248, SECTOR as u32);
    put_u32(&mut sectors[258], 252, 0);
    put_u16(&mut sectors[258], 256, 0);
    put_u32(&mut sectors[258], 264, 6);
    put_u32(&mut sectors[258], 268, 1);
    sectors[258][440] = 1; // type-1 map
    sectors[258][441] = 6;
    put_u16(&mut sectors[258], 444, 0);
    sectors[259][0..2].copy_from_slice(&8u16.to_le_bytes());

    sectors[PART as usize][0..2].copy_from_slice(&256u16.to_le_bytes());
    put_u32(&mut sectors[PART as usize], 400, SECTOR as u32);
    put_u32(&mut sectors[PART as usize], 404, 1);
    put_u16(&mut sectors[PART as usize], 408, 0);
    sectors[(PART + 1) as usize] = file_entry(Some(&root_fid), 0, root_fid.len() as u64, true);
    sectors[(PART + 2) as usize] = file_entry(Some(&bdmv_fid), 0, bdmv_fid.len() as u64, true);
    sectors[(PART + 5) as usize] = file_entry(Some(&jar_fid), 0, jar_fid.len() as u64, true);
    sectors[(PART + 8) as usize] = file_entry(Some(&tmp_fid), 0, tmp_fid.len() as u64, true);
    sectors[(PART + 9) as usize] = file_entry(Some(&key_fid), 0, key_fid.len() as u64, true);
    sectors[(PART + 3) as usize][..index.len()].copy_from_slice(index);
    sectors[(PART + 4) as usize] = file_entry(None, 3, index.len() as u64, false);
    sectors[(PART + 6) as usize][..JAR_BYTES.len()].copy_from_slice(JAR_BYTES);
    sectors[(PART + 7) as usize] = file_entry(None, 6, JAR_BYTES.len() as u64, false);
    sectors[(PART + 10) as usize][..JAR_BYTES.len()].copy_from_slice(JAR_BYTES);
    sectors[(PART + 11) as usize] = file_entry(None, 10, JAR_BYTES.len() as u64, false);

    sectors.concat()
}

fn disc_vfs() -> bdj::DiscVfs {
    bdj::DiscVfs::new(Arc::new(MemorySource::new(build_disc_image())))
}

struct Method {
    access: u16,
    name_idx: u16,
    desc_idx: u16,
    /// `None` for native and abstract methods, which have no `Code` attribute.
    code: Option<Vec<u8>>,
}

impl Method {
    fn java(access: u16, name_idx: u16, desc_idx: u16, bytes: Vec<u8>) -> Self {
        Method { access, name_idx, desc_idx, code: Some(bytes) }
    }

    fn native(access: u16, name_idx: u16, desc_idx: u16) -> Self {
        Method { access, name_idx, desc_idx, code: None }
    }
}

struct Assembler {
    entries: Vec<Option<Vec<u8>>>,
}

impl Assembler {
    fn new() -> Self {
        Self { entries: Vec::new() }
    }

    fn add(&mut self, tag: u8, payload: &[u8]) -> u16 {
        let idx = (self.entries.len() + 1) as u16;
        let mut v = Vec::with_capacity(1 + payload.len());
        v.push(tag);
        v.extend_from_slice(payload);
        self.entries.push(Some(v));
        idx
    }

    fn utf8(&mut self, s: &str) -> u16 {
        let mut payload = Vec::with_capacity(2 + s.len());
        payload.extend_from_slice(&(s.len() as u16).to_be_bytes());
        payload.extend_from_slice(s.as_bytes());
        self.add(1, &payload)
    }

    fn class(&mut self, name: &str) -> u16 {
        let u = self.utf8(name);
        self.add(7, &u.to_be_bytes())
    }

    fn build(
        &mut self,
        this_idx: u16,
        super_idx: Option<u16>,
        access: u16,
        methods: &[Method],
    ) -> Vec<u8> {
        let code_name = self.utf8("Code");
        let mut b = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        b.extend_from_slice(&0u16.to_be_bytes()); // minor
        b.extend_from_slice(&52u16.to_be_bytes()); // major
        b.extend_from_slice(&((self.entries.len() + 1) as u16).to_be_bytes());
        for e in self.entries.iter().flatten() {
            b.extend_from_slice(e);
        }
        b.extend_from_slice(&access.to_be_bytes());
        b.extend_from_slice(&this_idx.to_be_bytes());
        b.extend_from_slice(&super_idx.unwrap_or(0).to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes()); // interfaces
        b.extend_from_slice(&0u16.to_be_bytes()); // fields
        b.extend_from_slice(&(methods.len() as u16).to_be_bytes());
        for m in methods {
            b.extend_from_slice(&m.access.to_be_bytes());
            b.extend_from_slice(&m.name_idx.to_be_bytes());
            b.extend_from_slice(&m.desc_idx.to_be_bytes());
            match &m.code {
                Some(bytes) => {
                    b.extend_from_slice(&1u16.to_be_bytes()); // attributes_count
                    b.extend_from_slice(&code_name.to_be_bytes());
                    let body_len = 2 + 2 + 4 + bytes.len() as u32 + 2 + 2;
                    b.extend_from_slice(&body_len.to_be_bytes());
                    b.extend_from_slice(&3u16.to_be_bytes()); // max_stack
                    b.extend_from_slice(&1u16.to_be_bytes()); // max_locals
                    b.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
                    b.extend_from_slice(bytes);
                    b.extend_from_slice(&0u16.to_be_bytes()); // exception table
                    b.extend_from_slice(&0u16.to_be_bytes()); // attributes
                }
                None => b.extend_from_slice(&0u16.to_be_bytes()),
            }
        }
        b.extend_from_slice(&0u16.to_be_bytes()); // class attributes
        b
    }
}

/// Declares `getClass` because the corelib natives bind to it.
fn object_class_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("java/lang/Object");
    let init = Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), vec![0xb1]);
    let get_class =
        Method::native(0x0001 | 0x0100, a.utf8("getClass"), a.utf8("()Ljava/lang/Class;"));
    a.build(this_idx, None, 0x0001, &[init, get_class])
}

/// The strings are what the program prints to `System.out`.
fn acceptance_world() -> (Machine, Arc<Mutex<Vec<String>>>) {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut m = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut m);
    m.set_vfs(Arc::new(disc_vfs()));
    m.add_host_classes(vec![("acceptance/MenuXlet", MENU_XLET_CLASS.to_vec())]);
    let captured: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink: bdj_vm::vfs::OutputSink = {
        let captured = Arc::clone(&captured);
        Arc::new(move |text: &str| captured.lock().unwrap().push(text.to_string()))
    };
    m.set_output_sink(Arc::new(sink));
    (m, captured)
}

#[test]
fn acceptance_output_is_byte_identical_to_the_jdk27_reference() {
    let (mut m, captured) = acceptance_world();
    m.invoke_static("acceptance/MenuXlet", "run", "()V", &[])
        .unwrap_or_else(|e| panic!("MenuXlet.run: {e}"));
    let got = captured.lock().unwrap().concat();
    let want = REFERENCE_OUTPUT;
    if got != want {
        let gl: Vec<&str> = got.lines().collect();
        let wl: Vec<&str> = want.lines().collect();
        let mut report = String::new();
        for i in 0..gl.len().max(wl.len()) {
            let g = gl.get(i).copied().unwrap_or("<eof>");
            let w = wl.get(i).copied().unwrap_or("<eof>");
            if g != w {
                report.push_str(&format!("line {}: VM {g:?} != JDK {w:?}\n", i + 1));
                if report.lines().count() >= 5 {
                    break;
                }
            }
        }
        panic!(
            "acceptance output diverged from the JDK 27 reference\n\
             (VM {} bytes / {} lines, reference {} bytes / {} lines)\n{}",
            got.len(),
            gl.len(),
            want.len(),
            wl.len(),
            report
        );
    }
    // `println` must hand over each line on its own.
    assert!(captured.lock().unwrap().len() > 10, "expected per-line chunks");
}

/// Walks the local headers, as the program does. The jar is stored uncompressed.
fn scan_stored_entries(jar: &[u8]) -> Vec<(String, Vec<u8>)> {
    let le16 = |at: usize| u16::from_le_bytes([jar[at], jar[at + 1]]) as usize;
    let le32 = |at: usize| {
        u32::from_le_bytes([jar[at], jar[at + 1], jar[at + 2], jar[at + 3]]) as usize
    };
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + 30 <= jar.len()
        && jar[off] == b'P'
        && jar[off + 1] == b'K'
        && jar[off + 2] == 3
        && jar[off + 3] == 4
    {
        let flags = le16(off + 6);
        let method = le16(off + 8);
        let csize = le32(off + 18);
        let usize_ = le32(off + 22);
        let nlen = le16(off + 26);
        let elen = le16(off + 28);
        assert_eq!(method, 0, "the committed jar must be STORED (method 0)");
        assert_eq!(flags & 8, 0, "the committed jar must carry no data descriptor");
        let data_start = off + 30 + nlen + elen;
        assert!(data_start + csize <= jar.len(), "truncated local header");
        let name = String::from_utf8(jar[off + 30..off + 30 + nlen].to_vec())
            .expect("ASCII entry names");
        let data = jar[data_start..data_start + usize_].to_vec();
        assert_eq!(data.len(), csize, "stored: csize == usize");
        out.push((name, data));
        off = data_start + csize;
    }
    assert!(!out.is_empty(), "the committed jar yielded no entries");
    out
}

#[test]
fn jar_entry_reads_match_the_committed_bytes() {
    let vfs = disc_vfs();
    let entries = scan_stored_entries(JAR_BYTES);
    for (name, data) in &entries {
        if data.is_empty() {
            // Directories cannot be read as files.
            continue;
        }
        let via_seam = vfs
            .read_file(&format!("/BDMV/JAR/00001.jar!/{name}"))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(via_seam, *data, "jar!/ read of {name}");
    }
    // The reference output has a size and a signed byte sum for each file in the jar.
    for (name, data) in &entries {
        if data.is_empty() {
            continue;
        }
        let sum: i64 = data.iter().map(|b| *b as i8 as i64).sum();
        let line = format!(" {}={}:{}", name, data.len(), sum);
        assert!(
            REFERENCE_OUTPUT.contains(&line),
            "the reference capture lacks the zip row {line:?}"
        );
    }
}

#[test]
fn agreed_key_serves_the_committed_jar_bytes_from_the_disc() {
    let vfs = disc_vfs();
    assert_eq!(
        vfs.read_file("/tmp/bodyjar-acceptance/00001.jar").unwrap(),
        JAR_BYTES
    );
    assert!(vfs.exists("/tmp/bodyjar-acceptance"));
    assert!(vfs.is_directory("/tmp/bodyjar-acceptance"));
    assert_eq!(
        vfs.list("/tmp/bodyjar-acceptance").unwrap(),
        vec!["00001.jar".to_string()]
    );
    assert_eq!(
        vfs.read_file("/BDMV/JAR/00001.jar!/menu.bin").unwrap(),
        scan_stored_entries(JAR_BYTES)
            .into_iter()
            .find(|(n, _)| n == "menu.bin")
            .map(|(_, d)| d)
            .unwrap()
    );
}

#[test]
fn frame_workload_checksum_matches_the_reference() {
    let (mut m, _captured) = acceptance_world();
    let out = m
        .invoke_static(
            "acceptance/MenuXlet",
            "frameWorkload",
            "(I)J",
            &[Value::Int(96)],
        )
        .expect("frameWorkload");
    let got = match out {
        Some(Value::Long(l)) => l.to_string(),
        other => panic!("expected long, got {other:?}"),
    };
    let row = REFERENCE_OUTPUT
        .lines()
        .find(|l| l.starts_with("frameWorkload 96 = "))
        .expect("the reference capture carries the frameWorkload row");
    assert_eq!(row, &format!("frameWorkload 96 = {got}"));
}

