use std::path::Path;

use bdj_platform::harness::Harness;

/// A platform with every class under `classes/` on its application classpath.
pub fn harness() -> Harness {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/awt/classes");
    let mut classes = Vec::new();
    for entry in std::fs::read_dir(root.join("awt")).expect("compiled fixtures") {
        let path = entry.expect("fixture").path();
        let stem = path.file_stem().and_then(|s| s.to_str()).expect("class name");
        let name: &'static str = Box::leak(format!("awt/{stem}").into_boxed_str());
        classes.push((name, std::fs::read(&path).expect("class bytes")));
    }
    Harness::new(classes)
}

/// Splits `== name` sections out of captured output.
pub fn section<'a>(out: &'a str, name: &str) -> &'a str {
    let head = format!("== {name}\n");
    let start = out.find(&head).unwrap_or_else(|| panic!("no section {name} in:\n{out}")) + head.len();
    let rest = &out[start..];
    &rest[..rest.find("== ").unwrap_or(rest.len())]
}
