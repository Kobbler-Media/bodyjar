//! Writes the platform's own classfiles to a directory, for compiling test fixtures
//! against exactly the API surface an application sees.

use std::path::Path;

fn main() -> std::io::Result<()> {
    let out = std::env::args().nth(1).expect("usage: dump_classes <dir>");
    for (name, bytes) in bdj_platform::lifecycle::platform_classes() {
        let path = Path::new(&out).join(format!("{name}.class"));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, bytes)?;
    }
    Ok(())
}
