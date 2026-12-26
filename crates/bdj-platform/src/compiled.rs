//! The platform classes written in Java: `java/src`, compiled by
//! `java/gen.sh` and checked in under `java/classes`.

const CLASSES: &[(&str, &[u8])] = &include!("../java/classes.in");

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    CLASSES.iter().map(|(name, bytes)| (*name, bytes.to_vec())).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn class_files(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("java/classes") {
            let entry = entry.expect("entry");
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                class_files(&entry.path(), &format!("{name}/"), out);
            } else {
                out.push(name.trim_end_matches(".class").to_string());
            }
        }
    }

    #[test]
    fn the_list_names_every_compiled_class() {
        let mut found = Vec::new();
        class_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("java/classes"), "", &mut found);
        found.sort_unstable();
        let listed: Vec<&str> = super::CLASSES.iter().map(|(name, _)| *name).collect();
        assert_eq!(listed, found, "run java/gen.sh");
    }
}
