//! Writes every corelib class to a directory (`java/gen.sh` compiles against it).

fn main() -> std::io::Result<()> {
    let out = std::env::args().nth(1).expect("usage: dump_corelib <dir>");
    for (name, bytes) in bdj_corelib::classes() {
        let path = std::path::Path::new(&out).join(format!("{name}.class"));
        std::fs::create_dir_all(path.parent().expect("class path has a parent"))?;
        std::fs::write(path, bytes)?;
    }
    Ok(())
}
