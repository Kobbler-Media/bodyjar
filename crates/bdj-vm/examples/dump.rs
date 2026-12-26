//! Prints every decoded instruction of a fixture class, to compare with `javap -c`.

use bdj_vm::{MapClassLoader, Machine};

fn main() {
    let path = std::env::args().nth(1).expect("usage: dump <class-file> [internal/name]");
    let bytes = std::fs::read(&path).expect("read");
    let name = std::env::args().nth(2).unwrap_or_else(|| {
        let p = std::path::Path::new(&path);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Calc");
        let dir = p.parent().and_then(|d| d.file_stem()).and_then(|s| s.to_str()).unwrap_or("exec");
        format!("{dir}/{stem}")
    });
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_class());
    loader.insert(&name, bytes);
    let mut machine = Machine::new(Box::new(loader));
    let entry = machine.load_class(&name).expect("load");
    for m in &entry.methods {
        println!(
            "== {}{} {}",
            m.name,
            m.descriptor,
            if m.is_native { "(native)" } else { "" }
        );
        if let Some(code) = &m.code {
            let b = &code.bytes;
            let mut pc = 0usize;
            while pc < b.len() {
                match bdj_vm::decoder::decode(b, pc, entry.major_version) {
                    Ok((ins, next)) => {
                        println!("  {pc:4}: {ins:?} -> {next}");
                        pc = next;
                    }
                    Err(e) => {
                        println!("  {pc:4}: <trap: {e}>");
                        break;
                    }
                }
            }
        }
    }
}

fn object_class() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 32]);
    for _ in 0..7 {
        out.extend_from_slice(&0u16.to_be_bytes());
    }
    out
}