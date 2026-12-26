//! Loads every JAR of a real disc and parses every class in them. The expected numbers belong to one
//! disc.
//!
//! `cargo test -p bdj-disc --test manual_jar -- --ignored --nocapture`

#[path = "../../../tests/disc_image.rs"]
mod disc_image;

use std::collections::BTreeMap;
use std::sync::Arc;

use bdj_disc::{Bdmv, JarFile, LocalDiscSource, UdfImage};

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn xlet_jars_load() {
    let path = disc_image::disc_image();
    let udf = UdfImage::open(Arc::new(LocalDiscSource::open(&path).expect("open ISO")))
        .expect("open UDF image");

    let jar_dir = udf.list("/BDMV/JAR").expect("list /BDMV/JAR");
    let jar_names: Vec<String> = jar_dir
        .iter()
        .filter(|e| !e.is_dir && e.name.to_ascii_lowercase().ends_with(".jar"))
        .map(|e| e.name.clone())
        .collect();
    println!("/BDMV/JAR/: {} entries, {} .jar files", jar_dir.len(), jar_names.len());
    assert!(!jar_names.is_empty(), "no JARs under /BDMV/JAR");

    // Maps (JAR, class name) to major version. Obfuscated JARs reuse class names such as `a`.
    let mut classes: BTreeMap<(String, String), u16> = BTreeMap::new();
    let mut total_entries = 0usize;
    let mut per_jar: Vec<(String, usize, usize)> = Vec::new(); // (name, entries, classes)

    for name in &jar_names {
        let jar_path = format!("/BDMV/JAR/{name}");
        let jar = JarFile::from_disc(&udf, &jar_path)
            .unwrap_or_else(|e| panic!("open {jar_path}: {e}"));
        let entries = jar.entries().count();
        total_entries += entries;
        let mut jar_classes = 0usize;
        for entry in jar.entries() {
            if !entry.name.ends_with(".class") {
                continue;
            }
            let data = jar
                .read(&entry.name)
                .unwrap_or_else(|e| panic!("read {}!{name}: {e}", entry.name));
            let cf = bdj_classfile::parse(&data)
                .unwrap_or_else(|e| panic!("parse {}!{name}: {e}", entry.name));
            let class_name = entry.name.trim_end_matches(".class").replace('/', ".");
            let major = cf.major_version();
            let key = (name.clone(), class_name.clone());
            assert!(
                !classes.contains_key(&key),
                "duplicate class {class_name} within {name}"
            );
            classes.insert(key, major);
            jar_classes += 1;
        }
        println!("  {name}: {entries} entries, {jar_classes} classes");
        per_jar.push((name.clone(), entries, jar_classes));
    }

    let total_classes = classes.len();
    println!(
        "TOTAL: {} JARs, {total_entries} entries, {total_classes} classes parsed \
         with zero errors",
        jar_names.len()
    );

    // BD-J discs carry class files from Java 1.1 (45) to at most Java 8 (52).
    let mut versions: BTreeMap<u16, usize> = BTreeMap::new();
    for &major in classes.values() {
        *versions.entry(major).or_default() += 1;
    }
    let hist: Vec<(u16, usize)> = versions.iter().map(|(m, c)| (*m, *c)).collect();
    for (major, count) in hist {
        let java = if major < 50 {
            format!("1.{}", major - 44)
        } else {
            format!("{}", major - 44)
        };
        println!("  classfile major {major} (Java {java}): {count} classes");
        assert!(
            (45..=52).contains(&major),
            "classfile major {major} outside the BD-J era range 45..=52"
        );
    }

    let bdjos = Bdmv::new(&udf).referenced_bdjos().expect("referenced BDJOs");
    for app in bdjos.iter().flat_map(|bdjo| &bdjo.apps) {
        let key = (format!("{}.jar", app.base_dir), app.initial_class.clone());
        assert!(classes.contains_key(&key), "{key:?} is not in the disc's JARs");
    }

    assert_eq!(jar_names.len(), EXPECTED_JARS, "JAR count changed");
    assert_eq!(total_classes, EXPECTED_CLASSES, "class count changed");
    assert_eq!(total_entries, EXPECTED_ENTRIES, "entry count changed");
    let _ = per_jar;

    println!("every class parsed");
}

const EXPECTED_JARS: usize = 9;
/// Central directory entries in all JARs.
const EXPECTED_ENTRIES: usize = 994;
const EXPECTED_CLASSES: usize = 901;