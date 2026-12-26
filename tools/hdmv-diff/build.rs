use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCES: &[&str] = &[
    "libbluray/hdmv/hdmv_vm.c",
    "libbluray/hdmv/mobj_parse.c",
    "libbluray/hdmv/mobj_print.c",
    "libbluray/register.c",
    "libbluray/bdnav/uo_mask.c",
    "libbluray/bdnav/bdmv_parse.c",
    "libbluray/decoders/graphics_controller.c",
    "libbluray/decoders/graphics_processor.c",
    "libbluray/decoders/ig_decode.c",
    "libbluray/decoders/pg_decode.c",
    "libbluray/decoders/m2ts_demux.c",
    "libbluray/decoders/pes_buffer.c",
    "libbluray/decoders/rle.c",
    "libbluray/decoders/textst_decode.c",
    "libbluray/decoders/textst_render.c",
    "util/bits.c",
    "util/logging.c",
    "util/mutex.c",
    "util/refcnt.c",
    "util/strutl.c",
];

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = std::env::var_os("LIBBLURAY_SRC")
        .map_or_else(|| here.join("../../thirdparty/libbluray"), PathBuf::from);
    let src = root.join("src");
    let oracle = Path::new(&std::env::var("OUT_DIR").unwrap()).join("oracle");
    // DEBUG makes libbluray seed RND with 1, as bdj-hdmv does.
    let status = Command::new("cc")
        .args(["-O1", "-g", "-w", "-DDEBUG", "-DHAVE_PTHREAD_H", "-D_GNU_SOURCE", "-pthread"])
        .arg("-I")
        .arg(&src)
        .arg("-I")
        .arg(src.join("libbluray"))
        .arg(here.join("oracle.c"))
        .args(SOURCES.iter().map(|s| src.join(s)))
        .arg("-o")
        .arg(&oracle)
        .status()
        .expect("a C compiler is installed");
    assert!(status.success(), "compiling the oracle failed; is LIBBLURAY_SRC set?");
    println!("cargo:rustc-env=ORACLE={}", oracle.display());
    println!("cargo:rerun-if-changed=oracle.c");
    println!("cargo:rerun-if-env-changed=LIBBLURAY_SRC");
}
