//! The core classes written in Java. Their sources are in `java/src`; `java/gen.sh` compiles them
//! into `java/classes`, which is checked in.

/// Every compiled class, as `(internal name, classfile)`.
pub const CLASSES: &[(&str, &[u8])] = &include!("../java/classes.in");

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn class_files(dir: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("java/classes") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                class_files(&path, out);
            } else {
                out.push(path.to_string_lossy().replace('\\', "/"));
            }
        }
    }

    #[test]
    fn the_list_names_every_compiled_class() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("java/classes");
        let mut found = Vec::new();
        class_files(&root, &mut found);
        let prefix = format!("{}/", root.to_string_lossy().replace('\\', "/"));
        let mut found: Vec<&str> = found
            .iter()
            .map(|p| p.trim_start_matches(&prefix).trim_end_matches(".class"))
            .collect();
        found.sort_unstable();
        let listed: Vec<&str> = super::CLASSES.iter().map(|(name, _)| *name).collect();
        assert_eq!(listed, found, "run java/gen.sh");
    }
}
