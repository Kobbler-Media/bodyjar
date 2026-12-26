//! `java.io` over the `Vfs` and the `System.out` sink, reached from hand-built bytecode.

mod common;

use std::sync::{Arc, Mutex};

use bdj_vm::{Machine, MapClassLoader, MemoryVfs, Value, Vfs};
use common::{object_class_bytes, Assembler, Method};

fn io_world(home: Option<&str>) -> (Machine, Arc<MemoryVfs>) {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut m = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut m);
    let vfs = Arc::new(MemoryVfs::new());
    vfs.insert("/home/menu.bin", vec![7, 8]);
    vfs.insert("/home/raf.bin", vec![10, 20, 30, 40]);
    m.set_vfs(vfs.clone());
    if let Some(h) = home {
        m.set_xlet_home(h);
    }
    (m, vfs)
}

fn i32_row(m: &mut Machine, method: &str) -> i32 {
    let out = m
        .invoke_static("files/Main", method, "()I", &[])
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    match out {
        Some(Value::Int(i)) => i,
        other => panic!("{method}: expected an int, got {other:?}"),
    }
}

/// Runs a `files/Main` method that must fault and returns the exception's internal class name.
fn fault_class(m: &mut Machine, method: &str) -> String {
    let err = m
        .invoke_static("files/Main", method, "()I", &[])
        .err()
        .unwrap_or_else(|| panic!("{method}: expected a fault"));
    let f = match err {
        bdj_vm::VmError::Java(f) => f,
        other => panic!("{method}: expected a Java fault, got {other:?}"),
    };
    f.java_class()
        .unwrap_or_else(|| panic!("{method}: fault has no java class: {f:?}"))
        .to_string()
}

fn string_result(m: &mut Machine, v: Option<&Value>) -> String {
    match v {
        Some(Value::Ref(obj)) => {
            let units = m.str_units_of(*obj).expect("string content");
            bdj_vm::objects::str_from_utf16(&units)
        }
        other => panic!("expected a string reference, got {other:?}"),
    }
}

const NEW: u8 = 0xbb;
const DUP: u8 = 0x59;
const SIPUSH: u8 = 0x11;
const LDC_W: u8 = 0x13;
const ILOAD_1: u8 = 0x1b;
const ILOAD_2: u8 = 0x1c;
const ALOAD_0: u8 = 0x2a;
const ISTORE_1: u8 = 0x3c;
const ISTORE_2: u8 = 0x3d;
const ASTORE_0: u8 = 0x4b;
const IADD: u8 = 0x60;
const IMUL: u8 = 0x68;
const I2L: u8 = 0x85;
const L2I: u8 = 0x88;
const IRETURN: u8 = 0xac;
const ARETURN: u8 = 0xb0;
const GETSTATIC: u8 = 0xb2;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const ARRAYLENGTH: u8 = 0xbe;
const BIPUSH: u8 = 0x10;
const ICONST_1: u8 = 0x04;
const ICONST_M1: u8 = 0x02;
const ICONST_0: u8 = 0x03;
const ICONST_2: u8 = 0x05;
const ICONST_3: u8 = 0x06;
const ALOAD_1: u8 = 0x2b;
const ASTORE_1: u8 = 0x4c;
const BASTORE: u8 = 0x54;
const NEWARRAY: u8 = 0xbc;

fn ldc_w(x: u16) -> Vec<u8> {
    let mut v = vec![LDC_W];
    v.extend_from_slice(&x.to_be_bytes());
    v
}

fn invokespecial(m: u16) -> Vec<u8> {
    let mut v = vec![INVOKESPECIAL];
    v.extend_from_slice(&m.to_be_bytes());
    v
}

fn invokevirtual(m: u16) -> Vec<u8> {
    let mut v = vec![INVOKEVIRTUAL];
    v.extend_from_slice(&m.to_be_bytes());
    v
}

fn invokestatic(m: u16) -> Vec<u8> {
    let mut v = vec![INVOKESTATIC];
    v.extend_from_slice(&m.to_be_bytes());
    v
}

fn new_dup(c: u16) -> Vec<u8> {
    let mut v = vec![NEW];
    v.extend_from_slice(&c.to_be_bytes());
    v.push(DUP);
    v
}

fn main_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("files/Main");
    let fis_idx = a.class("java/io/FileInputStream");
    let fos_idx = a.class("java/io/FileOutputStream");
    let raf_idx = a.class("java/io/RandomAccessFile");
    let file_idx = a.class("java/io/File");
    let sys_idx = a.class("java/lang/System");

    let s_menu = {
        let u = a.utf8("/home/menu.bin");
        a.add_string(u)
    };
    let s_menu_rel = {
        let u = a.utf8("menu.bin");
        a.add_string(u)
    };
    let s_url = {
        let u = a.utf8("file:/home/menu.bin");
        a.add_string(u)
    };
    let s_nope = {
        let u = a.utf8("/nope");
        a.add_string(u)
    };
    let s_out = {
        let u = a.utf8("/out.log");
        a.add_string(u)
    };
    let s_out2 = {
        let u = a.utf8("/out2.log");
        a.add_string(u)
    };
    let s_raf = {
        let u = a.utf8("/home/raf.bin");
        a.add_string(u)
    };
    let s_r = {
        let u = a.utf8("r");
        a.add_string(u)
    };
    let s_q = {
        let u = a.utf8("q");
        a.add_string(u)
    };
    let s_home = {
        let u = a.utf8("/home");
        a.add_string(u)
    };
    let s_hi = {
        let u = a.utf8("hi");
        a.add_string(u)
    };
    let s_userdir = {
        let u = a.utf8("user.dir");
        a.add_string(u)
    };

    let fis_init = {
        let n = a.name_and_type("<init>", "(Ljava/lang/String;)V");
        a.methodref(fis_idx, n)
    };
    let fis_read = {
        let n = a.name_and_type("read", "()I");
        a.methodref(fis_idx, n)
    };
    let fis_close = {
        let n = a.name_and_type("close", "()V");
        a.methodref(fis_idx, n)
    };
    let fos_init = {
        let n = a.name_and_type("<init>", "(Ljava/lang/String;)V");
        a.methodref(fos_idx, n)
    };
    let fos_write = {
        let n = a.name_and_type("write", "(I)V");
        a.methodref(fos_idx, n)
    };
    let fos_close = {
        let n = a.name_and_type("close", "()V");
        a.methodref(fos_idx, n)
    };
    let raf_init = {
        let n = a.name_and_type("<init>", "(Ljava/lang/String;Ljava/lang/String;)V");
        a.methodref(raf_idx, n)
    };
    let raf_read = {
        let n = a.name_and_type("read", "()I");
        a.methodref(raf_idx, n)
    };
    let raf_seek = {
        let n = a.name_and_type("seek", "(J)V");
        a.methodref(raf_idx, n)
    };
    let raf_length = {
        let n = a.name_and_type("length", "()J");
        a.methodref(raf_idx, n)
    };
    let file_init = {
        let n = a.name_and_type("<init>", "(Ljava/lang/String;)V");
        a.methodref(file_idx, n)
    };
    let m_file_exists = {
        let n = a.name_and_type("exists", "()Z");
        a.methodref(file_idx, n)
    };
    let m_file_is_dir = {
        let n = a.name_and_type("isDirectory", "()Z");
        a.methodref(file_idx, n)
    };
    let m_file_list = {
        let n = a.name_and_type("list", "()[Ljava/lang/String;");
        a.methodref(file_idx, n)
    };
    let sys_out = {
        // javac emits `System.out` as `Ljava/io/PrintStream;`, so the stub must match it.
        let n = a.name_and_type("out", "Ljava/io/PrintStream;");
        a.fieldref(sys_idx, n)
    };
    let ps_println = {
        let n = a.name_and_type("println", "(Ljava/lang/String;)V");
        let ps_idx = a.class("java/io/PrintStream");
        a.methodref(ps_idx, n)
    };
    let sys_get_property = {
        let n = a.name_and_type("getProperty", "(Ljava/lang/String;)Ljava/lang/String;");
        a.methodref(sys_idx, n)
    };
    let bis_idx = a.class("java/io/BufferedInputStream");
    let bais_idx = a.class("java/io/ByteArrayInputStream");
    let bis_init_in = {
        let n = a.name_and_type("<init>", "(Ljava/io/InputStream;)V");
        a.methodref(bis_idx, n)
    };
    let bis_read_range = {
        let n = a.name_and_type("read", "([BII)I");
        a.methodref(bis_idx, n)
    };
    let bais_init_arr = {
        let n = a.name_and_type("<init>", "([B)V");
        a.methodref(bais_idx, n)
    };

    let fis_read_of = |path: u16| {
        let mut v = new_dup(fis_idx);
        v.extend(ldc_w(path));
        v.extend(invokespecial(fis_init));
        v.extend(invokevirtual(fis_read));
        v.push(IRETURN);
        v
    };
    let fis_first = fis_read_of(s_menu);
    let fis_relative = fis_read_of(s_menu_rel);
    let fis_url = fis_read_of(s_url);
    let fis_missing = fis_read_of(s_nope);

    // open, close, read: the closed stream fault.
    let mut fis_closed = fis_read_of(s_menu);
    fis_closed.clear();
    fis_closed.extend(new_dup(fis_idx));
    fis_closed.extend(ldc_w(s_menu));
    fis_closed.extend(invokespecial(fis_init));
    fis_closed.push(ASTORE_0);
    fis_closed.push(ALOAD_0);
    fis_closed.extend(invokevirtual(fis_close));
    fis_closed.push(ALOAD_0);
    fis_closed.extend(invokevirtual(fis_read));
    fis_closed.push(IRETURN);

    let mut fos_writes = new_dup(fos_idx);
    fos_writes.extend(ldc_w(s_out));
    fos_writes.extend(invokespecial(fos_init));
    fos_writes.push(ASTORE_0);
    fos_writes.push(ALOAD_0);
    fos_writes.push(BIPUSH);
    fos_writes.push(65);
    fos_writes.extend(invokevirtual(fos_write));
    fos_writes.push(ALOAD_0);
    fos_writes.push(BIPUSH);
    fos_writes.push(66);
    fos_writes.extend(invokevirtual(fos_write));
    fos_writes.push(ALOAD_0);
    fos_writes.extend(invokevirtual(fos_close));
    fos_writes.push(ICONST_1);
    fos_writes.push(IRETURN);

    let mut fos_closed = new_dup(fos_idx);
    fos_closed.extend(ldc_w(s_out2));
    fos_closed.extend(invokespecial(fos_init));
    fos_closed.push(ASTORE_0);
    fos_closed.push(ALOAD_0);
    fos_closed.extend(invokevirtual(fos_close));
    fos_closed.push(ALOAD_0);
    fos_closed.push(BIPUSH);
    fos_closed.push(65);
    fos_closed.extend(invokevirtual(fos_write));
    fos_closed.push(ICONST_1);
    fos_closed.push(IRETURN);

    let mut raf_len = new_dup(raf_idx);
    raf_len.extend(ldc_w(s_raf));
    raf_len.extend(ldc_w(s_r));
    raf_len.extend(invokespecial(raf_init));
    raf_len.extend(invokevirtual(raf_length));
    raf_len.push(L2I);
    raf_len.push(IRETURN);

    // `read()`, `seek(2)`, `read()`, combined as first*256 + second: 2590.
    let mut raf_seek_read = new_dup(raf_idx);
    raf_seek_read.extend(ldc_w(s_raf));
    raf_seek_read.extend(ldc_w(s_r));
    raf_seek_read.extend(invokespecial(raf_init));
    raf_seek_read.push(ASTORE_0);
    raf_seek_read.push(ALOAD_0);
    raf_seek_read.extend(invokevirtual(raf_read));
    raf_seek_read.push(ISTORE_1);
    raf_seek_read.push(ALOAD_0);
    raf_seek_read.push(BIPUSH);
    raf_seek_read.push(2);
    raf_seek_read.push(I2L);
    raf_seek_read.extend(invokevirtual(raf_seek));
    raf_seek_read.push(ALOAD_0);
    raf_seek_read.extend(invokevirtual(raf_read));
    raf_seek_read.push(ISTORE_2);
    raf_seek_read.push(ILOAD_1);
    raf_seek_read.push(SIPUSH);
    raf_seek_read.extend_from_slice(&256u16.to_be_bytes());
    raf_seek_read.push(IMUL);
    raf_seek_read.push(ILOAD_2);
    raf_seek_read.push(IADD);
    raf_seek_read.push(IRETURN);

    // `seek(100)` then `read()` is past the end and gives -1.
    let mut raf_past = new_dup(raf_idx);
    raf_past.extend(ldc_w(s_raf));
    raf_past.extend(ldc_w(s_r));
    raf_past.extend(invokespecial(raf_init));
    raf_past.push(ASTORE_0);
    raf_past.push(ALOAD_0);
    raf_past.push(BIPUSH);
    raf_past.push(100);
    raf_past.push(I2L);
    raf_past.extend(invokevirtual(raf_seek));
    raf_past.push(ALOAD_0);
    raf_past.extend(invokevirtual(raf_read));
    raf_past.push(IRETURN);

    let mut raf_bad = new_dup(raf_idx);
    raf_bad.extend(ldc_w(s_raf));
    raf_bad.extend(ldc_w(s_q));
    raf_bad.extend(invokespecial(raf_init));
    raf_bad.push(ASTORE_0);
    raf_bad.push(ALOAD_0);
    raf_bad.extend(invokevirtual(raf_read));
    raf_bad.push(IRETURN);

    let mut file_exists = new_dup(file_idx);
    file_exists.extend(ldc_w(s_menu));
    file_exists.extend(invokespecial(file_init));
    file_exists.extend(invokevirtual(m_file_exists));
    file_exists.push(IRETURN);

    let mut file_is_dir = new_dup(file_idx);
    file_is_dir.extend(ldc_w(s_home));
    file_is_dir.extend(invokespecial(file_init));
    file_is_dir.extend(invokevirtual(m_file_is_dir));
    file_is_dir.push(IRETURN);

    // `/home` holds two files.
    let mut file_list_len = new_dup(file_idx);
    file_list_len.extend(ldc_w(s_home));
    file_list_len.extend(invokespecial(file_init));
    file_list_len.extend(invokevirtual(m_file_list));
    file_list_len.push(ARRAYLENGTH);
    file_list_len.push(IRETURN);

    let mut sink_println = vec![GETSTATIC];
    sink_println.extend_from_slice(&sys_out.to_be_bytes());
    sink_println.extend(ldc_w(s_hi));
    sink_println.extend(invokevirtual(ps_println));
    sink_println.push(ICONST_1);
    sink_println.push(IRETURN);

    let mut user_dir = ldc_w(s_userdir);
    user_dir.extend(invokestatic(sys_get_property));
    user_dir.push(ARETURN);

    // `BufferedInputStream.read(byte[], int, int)` range checks, which in the JDK throw an
    // `IndexOutOfBoundsException` with no message. local0 is {1,2,3}, local1 a stream over it.
    let bis_guard_setup = {
        let mut v = vec![ICONST_3, NEWARRAY, 8]; // new byte[3]
        v.extend([DUP, ICONST_0, ICONST_1, BASTORE]);
        v.extend([DUP, ICONST_1, ICONST_2, BASTORE]);
        v.extend([DUP, ICONST_2, ICONST_3, BASTORE]);
        v.push(ASTORE_0);
        v.extend(new_dup(bis_idx));
        v.extend(new_dup(bais_idx));
        v.push(ALOAD_0);
        v.extend(invokespecial(bais_init_arr));
        v.extend(invokespecial(bis_init_in));
        v.push(ASTORE_1);
        v
    };
    let bis_range_row = |off: u8, len: u8| {
        let mut v = bis_guard_setup.clone();
        v.push(ALOAD_1);
        v.extend([ICONST_1, NEWARRAY, 8]); // new byte[1]
        v.push(off);
        v.push(len);
        v.extend(invokevirtual(bis_read_range));
        v.push(IRETURN);
        v
    };
    let bis_range_oob = bis_range_row(ICONST_0, ICONST_2); // off+len = 2 > 1
    let bis_range_neg = bis_range_row(ICONST_M1, ICONST_1); // off < 0
    let bis_range_legal = bis_range_row(ICONST_0, ICONST_1); // off+len == 1

    let d_i = a.utf8("()I");
    let d_str = a.utf8("()Ljava/lang/String;");
    let st = 0x0001 | 0x0008 | 0x0010; // public static
    let ms = vec![
        Method::java(st, a.utf8("fisFirst"), d_i, 3, 0, fis_first),
        Method::java(st, a.utf8("fisRelative"), d_i, 3, 0, fis_relative),
        Method::java(st, a.utf8("fisUrl"), d_i, 3, 0, fis_url),
        Method::java(st, a.utf8("fisMissing"), d_i, 3, 0, fis_missing),
        Method::java(st, a.utf8("fisClosed"), d_i, 1, 1, fis_closed),
        Method::java(st, a.utf8("fosWrites"), d_i, 2, 1, fos_writes),
        Method::java(st, a.utf8("fosClosed"), d_i, 2, 1, fos_closed),
        Method::java(st, a.utf8("rafLen"), d_i, 4, 0, raf_len),
        Method::java(st, a.utf8("rafSeekRead"), d_i, 4, 3, raf_seek_read),
        Method::java(st, a.utf8("rafPastEnd"), d_i, 3, 1, raf_past),
        Method::java(st, a.utf8("rafBadMode"), d_i, 1, 1, raf_bad),
        Method::java(st, a.utf8("fileExists"), d_i, 3, 0, file_exists),
        Method::java(st, a.utf8("fileIsDir"), d_i, 3, 0, file_is_dir),
        Method::java(st, a.utf8("fileListLen"), d_i, 3, 0, file_list_len),
        Method::java(st, a.utf8("sinkPrintln"), d_i, 2, 0, sink_println),
        Method::java(st, a.utf8("userDir"), d_str, 1, 0, user_dir),
        Method::java(st, a.utf8("bisRangeOob"), d_i, 5, 2, bis_range_oob),
        Method::java(st, a.utf8("bisRangeNegOff"), d_i, 5, 2, bis_range_neg),
        Method::java(st, a.utf8("bisRangeLegal"), d_i, 5, 2, bis_range_legal),
    ];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

/// Path rules as libbluray's `BDFileSystem`: relative paths are under the xlet home, a `file:`
/// scheme is stripped and `.jar!/` is left to the disc adapter.
#[test]
fn path_resolution_rules() {
    assert_eq!(bdj_vm::vfs::resolve_path("/home", "/abs/path"), "/abs/path");
    assert_eq!(bdj_vm::vfs::resolve_path("/home", "rel/path"), "/home/rel/path");
    assert_eq!(bdj_vm::vfs::resolve_path("/home/", "rel"), "/home/rel");
    assert_eq!(bdj_vm::vfs::resolve_path("", "rel"), "rel");
    assert_eq!(bdj_vm::vfs::resolve_path("", "/abs"), "/abs");
    assert_eq!(
        bdj_vm::vfs::normalize_resource_path("file:/tmp/VFSCache/BDMV/JAR/00001.jar!/menu.bin"),
        "/tmp/VFSCache/BDMV/JAR/00001.jar!/menu.bin"
    );
    assert_eq!(
        bdj_vm::vfs::resolve_path("/home", "file:/x.jar!/menu.bin"),
        "/x.jar!/menu.bin"
    );
}

#[test]
fn file_input_stream_reads_through_the_seam() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    assert_eq!(i32_row(&mut m, "fisFirst"), 7);
}

/// libbluray's `Libbluray.java` sets `user.dir` to the xlet home.
#[test]
fn relative_paths_root_at_the_xlet_home() {
    let (mut m, _vfs) = io_world(Some("/home"));
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    assert_eq!(i32_row(&mut m, "fisRelative"), 7);
}

#[test]
fn file_url_scheme_is_stripped() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    assert_eq!(i32_row(&mut m, "fisUrl"), 7);
}

#[test]
fn missing_path_fault_taxonomy() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes.clone())]);
    assert_eq!(
        fault_class(&mut m, "fisMissing"),
        "java/io/FileNotFoundException"
    );

    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, b) in bdj_corelib::classes() {
        loader.insert(name, b);
    }
    let mut bare = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut bare);
    bare.add_host_classes(vec![("files/Main", bytes.clone())]);
    assert_eq!(fault_class(&mut bare, "fisMissing"), "java/io/IOException");
}

/// The JDK's message here is "Stream Closed".
#[test]
fn closed_streams_fault_ioexception() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    assert_eq!(fault_class(&mut m, "fisClosed"), "java/io/IOException");
    assert_eq!(fault_class(&mut m, "fosClosed"), "java/io/IOException");
}

#[test]
fn file_output_stream_writes_reach_the_vfs() {
    let (mut m, vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    assert_eq!(i32_row(&mut m, "fosWrites"), 1);
    assert_eq!(vfs.read_file("/out.log").unwrap(), vec![65, 66]);
}

#[test]
fn random_access_file_over_the_whole_file_buffer() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    assert_eq!(i32_row(&mut m, "rafLen"), 4);
    assert_eq!(i32_row(&mut m, "rafSeekRead"), 10 * 256 + 30);
    assert_eq!(i32_row(&mut m, "rafPastEnd"), -1);
    assert_eq!(
        fault_class(&mut m, "rafBadMode"),
        "java/lang/IllegalArgumentException"
    );
}

#[test]
fn file_surface_over_the_seam() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    assert_eq!(i32_row(&mut m, "fileExists"), 1);
    assert_eq!(i32_row(&mut m, "fileIsDir"), 1);
    assert_eq!(i32_row(&mut m, "fileListLen"), 2);
}

#[test]
fn system_out_reaches_the_host_sink() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    let captured: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink: bdj_vm::vfs::OutputSink = {
        let captured = Arc::clone(&captured);
        Arc::new(move |text: &str| captured.lock().unwrap().push(text.to_string()))
    };
    m.set_output_sink(Arc::new(sink));
    assert_eq!(i32_row(&mut m, "sinkPrintln"), 1);
    let lines = captured.lock().unwrap().clone();
    assert_eq!(lines, vec!["hi\n".to_string()]);
}

#[test]
fn user_dir_tracks_the_xlet_home() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);
    let d = m
        .invoke_static("files/Main", "userDir", "()Ljava/lang/String;", &[])
        .unwrap();
    assert_eq!(string_result(&mut m, d.as_ref()), "/");
    m.set_xlet_home("/hdvd");
    let d = m
        .invoke_static("files/Main", "userDir", "()Ljava/lang/String;", &[])
        .unwrap();
    assert_eq!(string_result(&mut m, d.as_ref()), "/hdvd");
}

/// Proxy threads use their BDJ group's app home. `set_xlet_home` clears the group homes.
#[test]
fn xlet_home_is_scoped_to_the_calling_bdj_group() {
    let (mut m, _vfs) = io_world(Some("/global"));
    m.set_xlet_home_for_group("1.2", "/app-one");
    m.set_xlet_home_for_group("3.4", "/app-two");

    let home_in_group = |group: &'static str, parts: bdj_vm::interp::ForkParts| {
        std::thread::spawn(move || {
            let mut child = bdj_vm::Machine::from_parts(parts);
            child.attach_current_thread(group);
            child.xlet_home()
        })
        .join()
        .expect("the group probe thread")
    };
    assert_eq!(home_in_group("1.2", m.fork_parts()), "/app-one");
    assert_eq!(home_in_group("3.4", m.fork_parts()), "/app-two");
    assert_eq!(home_in_group("9.9", m.fork_parts()), "/global");

    m.set_xlet_home("/host-override");
    assert_eq!(home_in_group("1.2", m.fork_parts()), "/host-override");
}

/// `off + len == length` is allowed, one more faults.
#[test]
fn bis_read_range_guards_are_jdk_shaped() {
    let (mut m, _vfs) = io_world(None);
    let bytes = main_bytes();
    m.add_host_classes(vec![("files/Main", bytes)]);

    assert_eq!(i32_row(&mut m, "bisRangeLegal"), 1);

    let err = match m.invoke_static("files/Main", "bisRangeOob", "()I", &[]) {
        Ok(_) => panic!("bisRangeOob must fault, not panic"),
        Err(e) => e,
    };
    match err {
        bdj_vm::VmError::Java(f) => {
            assert_eq!(
                f.java_class().map(|c| c.to_string()).as_deref(),
                Some("java/lang/IndexOutOfBoundsException")
            );
            assert_eq!(f.java_message(), None, "the JDK message is null");
        }
        other => panic!("bisRangeOob: expected a Java fault, got {other:?}"),
    }

    let err = match m.invoke_static("files/Main", "bisRangeNegOff", "()I", &[]) {
        Ok(_) => panic!("bisRangeNegOff must fault"),
        Err(e) => e,
    };
    match err {
        bdj_vm::VmError::Java(f) => {
            assert_eq!(
                f.java_class().map(|c| c.to_string()).as_deref(),
                Some("java/lang/IndexOutOfBoundsException")
            );
            assert_eq!(f.java_message(), None);
        }
        other => panic!("bisRangeNegOff: expected a Java fault, got {other:?}"),
    }
}
