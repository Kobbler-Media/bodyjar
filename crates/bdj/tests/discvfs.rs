//! Reads files and jar entries from a synthetic disc, through `DiscVfs` directly and through
//! `java.io.FileInputStream`.

use std::collections::HashMap;
use std::sync::Arc;

use bdj_disc::{JarFile, MemorySource};
use bdj_vm::vfs::{Vfs, VfsError};
use bdj_vm::{Machine, MapClassLoader, Value, VmError};

const JAR_BYTES: &[u8] = include_bytes!("../../bdj-vm/tests/fixtures/jarbytes/00001.jar");

// A minimal UDF image with an index, a good jar and a broken one.
//
// Block map, relative to PART:
//   0 FSD              | 1 root dir | 2 BDMV dir | 3 index data
//   4 index.bdmv FE    | 5 JAR dir  | 6 bad.jar data (4 garbage bytes)
//   7 bad.jar FE       | 8 jar data | 9 00001.jar FE

const SECTOR: usize = 2048;
const PART: u32 = 260;
const N_BLOCKS: u32 = 10;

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
    let root_fid: Vec<u8> = [fid(8, "", 1), fid(2, "BDMV", 2)].concat();
    let bdmv_fid: Vec<u8> = [
        fid(8, "", 2),
        fid(0, "index.bdmv", 4),
        fid(2, "JAR", 5),
    ]
    .concat();
    let jar_fid: Vec<u8> = [
        fid(8, "", 5),
        fid(0, "00001.jar", 9),
        fid(0, "bad.jar", 7),
    ]
    .concat();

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
    sectors[(PART + 3) as usize][..index.len()].copy_from_slice(index);
    sectors[(PART + 4) as usize] = file_entry(None, 3, index.len() as u64, false);
    // Starts like a ZIP file but is not one.
    sectors[(PART + 6) as usize][..4].copy_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
    sectors[(PART + 7) as usize] = file_entry(None, 6, 4, false);
    sectors[(PART + 8) as usize][..JAR_BYTES.len()].copy_from_slice(JAR_BYTES);
    sectors[(PART + 9) as usize] = file_entry(None, 8, JAR_BYTES.len() as u64, false);

    sectors.concat()
}

fn disc_vfs() -> bdj::DiscVfs {
    bdj::DiscVfs::new(Arc::new(MemorySource::new(build_disc_image())))
}

#[test]
fn plain_files_read_through_the_udf_layer() {
    let vfs = disc_vfs();
    assert_eq!(vfs.read_file("/BDMV/index.bdmv").unwrap(), b"index data\n");
    assert!(vfs.exists("/BDMV/index.bdmv"));
    assert!(vfs.exists("/BDMV"));
    assert!(vfs.is_directory("/BDMV"));
    assert!(!vfs.is_directory("/BDMV/index.bdmv"));
    assert_eq!(
        vfs.list("/BDMV").unwrap(),
        vec!["JAR".to_string(), "index.bdmv".to_string()]
    );
    // Like the JDK, reading a directory fails as if it were missing.
    assert_eq!(vfs.read_file("/nope"), Err(VfsError::NotFound));
    assert_eq!(vfs.read_file("/BDMV"), Err(VfsError::NotFound));
    assert!(!vfs.exists("/nope"));
}

#[test]
fn jar_under_the_disc_opens_lazily_by_literal_path() {
    let vfs = disc_vfs();
    assert_eq!(
        vfs.read_file("/BDMV/JAR/00001.jar!/menu.bin").unwrap(),
        vec![7, 8, 9]
    );
    assert_eq!(
        vfs.read_file("/BDMV/JAR/00001.jar!/data/hello.txt").unwrap(),
        b"hello\n"
    );
    assert!(vfs.exists("/BDMV/JAR/00001.jar!/menu.bin"));
    assert!(vfs.is_directory("/BDMV/JAR/00001.jar!/data"));
    assert_eq!(
        vfs.list("/BDMV/JAR/00001.jar!/").unwrap(),
        vec!["data".to_string(), "menu.bin".to_string()]
    );
    assert_eq!(
        vfs.read_file("/BDMV/JAR/00001.jar!/nope"),
        Err(VfsError::NotFound)
    );
    assert!(!vfs.is_directory("/BDMV/JAR/00001.jar!/menu.bin"));
    assert_eq!(
        vfs.list("/BDMV/JAR/00001.jar!/menu.bin"),
        Err(VfsError::NotFound)
    );
    assert_eq!(
        vfs.list("/BDMV/JAR/00001.jar!/data/").unwrap(),
        vec!["hello.txt".to_string()]
    );
}

#[test]
fn jar_id_fallback_recovers_the_vfscache_url_shape() {
    // libbluray's J2SE classes pass paths in their cache folder, which is not on the disc. The
    // jar's number leads to the archive under /BDMV/JAR.
    let vfs = disc_vfs();
    assert_eq!(
        vfs.read_file(
            "/tmp/libbluray-bdj-cache/100d22e59d6d4/VFSCache/BDMV/JAR/00001.jar!/data/hello.txt"
        )
        .unwrap(),
        b"hello\n"
    );
    assert_eq!(
        vfs.read_file("/tmp/x/VFSCache/BDMV/JAR/99999.jar!/menu.bin"),
        Err(VfsError::NotFound)
    );
}

#[test]
fn corrupt_jar_is_io_never_not_found() {
    // A broken archive is an I/O error, not a missing file.
    let vfs = disc_vfs();
    assert!(matches!(
        vfs.read_file("/BDMV/JAR/bad.jar!/whatever"),
        Err(VfsError::Io(_))
    ));
}

#[test]
fn registered_jar_wins_over_lazy_opens() {
    // Registered jars win over paths on the disc.
    let vfs = disc_vfs();
    let standalone = Arc::new(
        JarFile::open(Arc::new(MemorySource::new(JAR_BYTES.to_vec()))).expect("valid jar"),
    );
    vfs.register_jar("00001", standalone);
    assert_eq!(
        vfs.read_file("/BDMV/JAR/00001.jar!/menu.bin").unwrap(),
        vec![7, 8, 9]
    );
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
    utf8s: HashMap<String, u16>,
}

impl Assembler {
    fn new() -> Self {
        Self { entries: Vec::new(), utf8s: HashMap::new() }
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
        if let Some(&i) = self.utf8s.get(s) {
            return i;
        }
        let mut payload = Vec::with_capacity(2 + s.len());
        payload.extend_from_slice(&(s.len() as u16).to_be_bytes());
        payload.extend_from_slice(s.as_bytes());
        let i = self.add(1, &payload);
        self.utf8s.insert(s.to_string(), i);
        i
    }

    fn class(&mut self, name: &str) -> u16 {
        let u = self.utf8(name);
        self.add(7, &u.to_be_bytes())
    }

    fn add_string(&mut self, utf8_idx: u16) -> u16 {
        self.add(8, &utf8_idx.to_be_bytes())
    }

    fn name_and_type(&mut self, name: &str, desc: &str) -> u16 {
        let n = self.utf8(name);
        let d = self.utf8(desc);
        self.add(12, &[n.to_be_bytes(), d.to_be_bytes()].concat())
    }

    fn methodref(&mut self, class_idx: u16, nat_idx: u16) -> u16 {
        self.add(10, &[class_idx.to_be_bytes(), nat_idx.to_be_bytes()].concat())
    }

    fn build(&mut self, this_idx: u16, super_idx: Option<u16>, access: u16, methods: &[Method]) -> Vec<u8> {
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
    let get_class = Method::native(0x0001 | 0x0100, a.utf8("getClass"), a.utf8("()Ljava/lang/Class;"));
    a.build(this_idx, None, 0x0001, &[init, get_class])
}

const NEW: u8 = 0xbb;
const DUP: u8 = 0x59;
const LDC_W: u8 = 0x13;
const IRETURN: u8 = 0xac;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKEVIRTUAL: u8 = 0xb6;

fn operand(op: u8, x: u16) -> Vec<u8> {
    let mut v = vec![op];
    v.extend_from_slice(&x.to_be_bytes());
    v
}

fn lit(a: &mut Assembler, s: &str) -> u16 {
    let u = a.utf8(s);
    a.add_string(u)
}

/// Encodes characters outside the BMP as surrogate pairs of three bytes each, as class files must
/// (JVMS 4.4.7).
fn lit_cesu8(a: &mut Assembler, s: &str) -> u16 {
    let mut bytes: Vec<u8> = Vec::with_capacity(s.len());
    for c in s.chars() {
        let cp = c as u32;
        if cp < 0x10000 {
            let mut buf = [0u8; 4];
            bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        } else {
            let v = cp - 0x10000;
            for half in [0xD800u32 + (v >> 10), 0xDC00 + (v & 0x3FF)] {
                bytes.push(0xE0 | ((half >> 12) as u8));
                bytes.push(0x80 | (((half >> 6) & 0x3F) as u8));
                bytes.push(0x80 | ((half & 0x3F) as u8));
            }
        }
    }
    let mut payload = Vec::with_capacity(2 + bytes.len());
    payload.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    payload.extend_from_slice(&bytes);
    let u = a.add(1, &payload);
    a.add_string(u)
}

/// Each method returns the first byte of one path, read with `FileInputStream`.
fn main_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("discvfs/Main");
    let fis_idx = a.class("java/io/FileInputStream");

    let s_menu = lit(&mut a, "/BDMV/JAR/00001.jar!/menu.bin");
    let s_hello = lit(&mut a, "/BDMV/JAR/00001.jar!/data/hello.txt");
    let s_url = lit(
        &mut a,
        "file:/tmp/libbluray-bdj-cache/100d22e59d6d4/VFSCache/BDMV/JAR/00001.jar!/menu.bin",
    );
    let s_missing = lit(&mut a, "/BDMV/JAR/00001.jar!/nope.bin");
    let s_plain = lit(&mut a, "/BDMV/index.bdmv");
    let s_rel = lit(&mut a, "menu.bin");
    // The last five bytes of the jar's path start inside the emoji.
    let s_hostile = lit_cesu8(&mut a, "/aa😀é.jar!/x");

    let fis_init = {
        let n = a.name_and_type("<init>", "(Ljava/lang/String;)V");
        a.methodref(fis_idx, n)
    };
    let fis_read = {
        let n = a.name_and_type("read", "()I");
        a.methodref(fis_idx, n)
    };

    let fis_read_of = |path: u16| {
        let mut v = vec![NEW];
        v.extend_from_slice(&fis_idx.to_be_bytes());
        v.push(DUP);
        v.extend(operand(LDC_W, path));
        v.extend(operand(INVOKESPECIAL, fis_init));
        v.extend(operand(INVOKEVIRTUAL, fis_read));
        v.push(IRETURN);
        v
    };

    let d_i = a.utf8("()I");
    let st = 0x0001 | 0x0008 | 0x0010; // public static final
    let ms = vec![
        Method::java(st, a.utf8("menuBin"), d_i, fis_read_of(s_menu)),
        Method::java(st, a.utf8("helloTxt"), d_i, fis_read_of(s_hello)),
        Method::java(st, a.utf8("urlShaped"), d_i, fis_read_of(s_url)),
        Method::java(st, a.utf8("missingEntry"), d_i, fis_read_of(s_missing)),
        Method::java(st, a.utf8("plainFile"), d_i, fis_read_of(s_plain)),
        Method::java(st, a.utf8("relativeMenu"), d_i, fis_read_of(s_rel)),
        Method::java(st, a.utf8("hostileEmoji"), d_i, fis_read_of(s_hostile)),
    ];
    a.build(this_idx, Some(obj_idx), 0x0031, &ms)
}

fn disc_world(xlet_home: Option<&str>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut m = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut m);
    m.set_vfs(Arc::new(disc_vfs()));
    if let Some(h) = xlet_home {
        m.set_xlet_home(h);
    }
    m.add_host_classes(vec![("discvfs/Main", main_bytes())]);
    m
}

fn i32_row(m: &mut Machine, method: &str) -> i32 {
    let out = m
        .invoke_static("discvfs/Main", method, "()I", &[])
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    match out {
        Some(Value::Int(i)) => i,
        other => panic!("{method}: expected an int, got {other:?}"),
    }
}

fn fault_class(m: &mut Machine, method: &str) -> String {
    let err = m
        .invoke_static("discvfs/Main", method, "()I", &[])
        .err()
        .unwrap_or_else(|| panic!("{method}: expected a fault"));
    match err {
        VmError::Java(f) => f
            .java_class()
            .unwrap_or_else(|| panic!("{method}: no java class: {f:?}"))
            .to_string(),
        other => panic!("{method}: expected a Java fault, got {other:?}"),
    }
}

#[test]
fn file_input_stream_reads_jar_resources_through_the_seam() {
    let mut m = disc_world(None);
    assert_eq!(i32_row(&mut m, "menuBin"), 7);
    assert_eq!(i32_row(&mut m, "helloTxt"), b'h' as i32);
    assert_eq!(i32_row(&mut m, "urlShaped"), 7);
    assert_eq!(i32_row(&mut m, "plainFile"), b'i' as i32);
}

#[test]
fn xlet_home_inside_the_jar_resolves_relative_resources() {
    let mut m = disc_world(Some("/BDMV/JAR/00001.jar!/"));
    assert_eq!(i32_row(&mut m, "relativeMenu"), 7);
    assert_eq!(i32_row(&mut m, "menuBin"), 7);
}

#[test]
fn missing_entry_faults_file_not_found() {
    let mut m = disc_world(None);
    assert_eq!(
        fault_class(&mut m, "missingEntry"),
        "java/io/FileNotFoundException"
    );
}

#[test]
fn hostile_char_boundary_path_faults_file_not_found() {
    let mut m = disc_world(None);
    assert_eq!(
        fault_class(&mut m, "hostileEmoji"),
        "java/io/FileNotFoundException"
    );
}