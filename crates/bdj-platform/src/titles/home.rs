//! Where a BDJO's base directory puts an app: the archive under
//! `BDMV/JAR` it loads from, and its home inside that archive.

fn split(base_dir: &str) -> (&str, &str) {
    let base = base_dir.trim_matches('/');
    base.split_once('/').unwrap_or((base, ""))
}

/// The disc path of the archive an app's base directory lies in.
pub fn jar_path(base_dir: &str) -> String {
    format!("/BDMV/JAR/{}.jar", split(base_dir).0)
}

/// The directory an app's relative paths resolve in.
pub(super) fn home(base_dir: &str) -> String {
    let inside = split(base_dir).1;
    let end = if inside.is_empty() { "" } else { "/" };
    format!("{}!/{inside}{end}", jar_path(base_dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_base_directory_names_an_archive_and_a_directory_in_it() {
        for (base, jar, inside) in [
            ("00001", "/BDMV/JAR/00001.jar", "/BDMV/JAR/00001.jar!/"),
            ("/00001/", "/BDMV/JAR/00001.jar", "/BDMV/JAR/00001.jar!/"),
            ("00001/base", "/BDMV/JAR/00001.jar", "/BDMV/JAR/00001.jar!/base/"),
            ("00002/a/b", "/BDMV/JAR/00002.jar", "/BDMV/JAR/00002.jar!/a/b/"),
        ] {
            assert_eq!((jar_path(base).as_str(), home(base).as_str()), (jar, inside), "{base}");
        }
    }
}
