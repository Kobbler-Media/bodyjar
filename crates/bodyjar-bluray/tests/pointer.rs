//! Compiles pointer.c against the headers and the shared library, and runs it.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(command: &mut Command) -> String {
    let output = command.output().unwrap_or_else(|e| panic!("{command:?}: {e}"));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {}\n{errors}", output.status);
    String::from_utf8(output.stdout).unwrap()
}

/// Only cargo knows where the library ends up.
fn library() -> PathBuf {
    let mut build = Command::new(env!("CARGO"));
    build.args(["build", "-p", "bodyjar-bluray", "--lib", "--message-format=json"]);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let messages = run(build.current_dir(env!("CARGO_MANIFEST_DIR")));
    let library = messages.split('"').find(|s| s.ends_with("/libbluray.so"));
    library.expect("a shared library").into()
}

fn play(name: &str, disc: Option<&Path>) {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let (shared, program) = (folder.join("libbluray.so.4"), folder.join("pointer"));
    let _ = std::fs::remove_file(&shared);
    std::fs::copy(library(), &shared).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-std=gnu11", "-Wall", "-Wextra", "-Werror", "-I"]).arg(crate_dir.join("include"));
    cc.arg(crate_dir.join("tests/pointer.c")).arg(&shared).arg("-o").arg(&program);
    run(cc.arg(format!("-Wl,-rpath,{}", folder.display())));
    run(Command::new(program).args(disc));
}

#[test]
fn calls_without_a_title_fail_cleanly() {
    play("pointer-without-disc", None);
}

#[test]
#[ignore = "needs the built test discs"]
fn a_tap_selects_a_button_of_a_bdj_menu() {
    let folder = std::env::var("BODYJAR_TEST_DISCS").unwrap_or_else(|_| {
        format!("{}/.cache/bodyjar-scratch/test-discs", std::env::var("HOME").unwrap())
    });
    play("pointer-on-a-menu", Some(&Path::new(&folder).join("discs/bdj-havi.iso")));
}
