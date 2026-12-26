//! Prints the visible API of a directory of classfiles in the form of
//! `tests/api/reference.txt`: `api_reference <class dir> <package prefix>...`.

use std::path::Path;

#[path = "../tests/api/surface.rs"]
#[allow(dead_code)]
mod surface;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("usage: api_reference <class dir> <package prefix>...");
    let mut all = surface::Surface::new();
    for prefix in args {
        walk(&Path::new(&dir).join(prefix), &mut all)?;
    }
    print!("{}", surface::to_text(&all));
    Ok(())
}

fn walk(dir: &Path, all: &mut surface::Surface) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, all)?;
        } else if path.extension().is_some_and(|e| e == "class") {
            surface::add(all, &std::fs::read(&path)?);
        }
    }
    Ok(())
}
