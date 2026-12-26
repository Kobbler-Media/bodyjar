//! Runs under node with `run.js`. Exits with 1 if the disc does not play to its end.

#[cfg(target_arch = "wasm32")]
fn main() {
    let url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "disc.iso".to_string());
    let lines = bodyjar_wasm_host::play_to_the_end(&url);
    let mut failed = false;
    for line in &lines {
        println!("{line}");
        failed |= line.starts_with("FAIL");
    }
    if failed {
        std::process::exit(1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("build this for wasm32-wasip1 and run it with run.js");
    std::process::exit(2);
}