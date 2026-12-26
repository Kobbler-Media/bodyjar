//! Writes every entry of a JAR in a disc image to a directory: `dump_jar <image> <jar path>
//! <directory>`.
use std::path::Path;
fn main() {
    let iso = std::env::args().nth(1).expect("iso");
    let jar_path = std::env::args().nth(2).expect("jar path in iso");
    let out = std::env::args().nth(3).expect("out dir");
    let source = std::sync::Arc::new(
        bdj_disc::LocalDiscSource::open(Path::new(&iso)).expect("open iso"),
    );
    let udf = bdj_disc::UdfImage::open(source as _).expect("udf");
    let jar = bdj_disc::JarFile::from_disc(&udf, &jar_path).expect("jar");
    for entry in jar.entries() {
        let name = entry.name.replace('/', "_");
        let bytes = jar.read_entry(entry).expect("read");
        std::fs::write(Path::new(&out).join(&name), &bytes).expect("write");
        println!("{} ({} bytes)", name, bytes.len());
    }
}
