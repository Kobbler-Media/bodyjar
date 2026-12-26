//! The files `java.io` sees, read and written whole. The host supplies them, as this crate knows
//! nothing of discs.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// Gets each piece of text printed to `System.out` or `System.err`.
pub type OutputSink = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VfsError {
    /// The path does not exist or is of the wrong kind. Java sees a `FileNotFoundException` or
    /// `false`.
    NotFound,
    /// The store cannot do this at all, such as writing to a disc.
    Unsupported(&'static str),
    /// The store failed. Java must not take this for a missing file.
    Io(String),
}

impl core::fmt::Display for VfsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            VfsError::NotFound => write!(f, "not found"),
            VfsError::Unsupported(what) => write!(f, "unsupported: {what}"),
            VfsError::Io(what) => write!(f, "io failure: {what}"),
        }
    }
}

/// Paths are separated by `/`.
pub trait Vfs: Send + Sync {
    /// `NotFound` also for a directory.
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError>;

    /// A file or a directory.
    fn exists(&self, path: &str) -> bool;

    fn is_directory(&self, path: &str) -> bool;

    /// The sorted names in a directory. `Unsupported` if the store cannot list, as `File.list`
    /// tells `null` from an empty array.
    fn list(&self, dir: &str) -> Result<Vec<String>, VfsError>;

    /// Creates or replaces the file.
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), VfsError>;

    /// A directory only if it is empty. `Ok(false)` if the path does not exist.
    fn delete(&self, path: &str) -> Result<bool, VfsError>;
}

/// Strips a `file:` scheme, which `URL.getPath()` leaves on paths into a jar. The `.jar!/` part is
/// for the [`Vfs`] to interpret.
pub fn normalize_resource_path(path: &str) -> String {
    match path.strip_prefix("file:") {
        Some(rest) => rest.to_string(),
        None => path.to_string(),
    }
}

/// A relative path is under `root`, the xlet's home. With an empty `root` it stays as it is.
pub fn resolve_path(root: &str, path: &str) -> String {
    let path = normalize_resource_path(path);
    if path.starts_with('/') {
        return path;
    }
    if root.is_empty() {
        return path;
    }
    if root.ends_with('/') {
        format!("{root}{path}")
    } else {
        format!("{root}/{path}")
    }
}

/// Files in memory. A directory exists as long as a file in it does.
#[derive(Default)]
pub struct MemoryVfs {
    files: RwLock<BTreeMap<String, Vec<u8>>>,
}

impl MemoryVfs {
    pub fn new() -> MemoryVfs {
        MemoryVfs {
            files: RwLock::new(BTreeMap::new()),
        }
    }

    /// `path` is stored as given. With doubled or trailing slashes it cannot be found.
    pub fn insert(&self, path: &str, data: Vec<u8>) {
        self.files
            .write()
            .expect("MemoryVfs lock poisoned")
            .insert(path.to_string(), data);
    }

    pub fn snapshot(&self) -> BTreeMap<String, Vec<u8>> {
        self.files.read().expect("MemoryVfs lock poisoned").clone()
    }
}

/// Collapses doubled slashes and drops a trailing one, except for the root.
fn norm(path: &str) -> String {
    let abs = path.starts_with('/');
    let mut out = String::with_capacity(path.len() + 1);
    let mut prev_slash = false;
    for ch in path.chars() {
        if ch == '/' {
            if !prev_slash {
                out.push('/');
            }
            prev_slash = true;
        } else {
            out.push(ch);
            prev_slash = false;
        }
    }
    while out.ends_with('/') && !(abs && out == "/") {
        out.pop();
    }
    if abs && out.is_empty() {
        out.push('/');
    }
    out
}

impl Vfs for MemoryVfs {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        let p = norm(path);
        let files = self.files.read().expect("MemoryVfs lock poisoned");
        match files.get(&p) {
            Some(data) => Ok(data.clone()),
            None => Err(VfsError::NotFound),
        }
    }

    fn exists(&self, path: &str) -> bool {
        let p = norm(path);
        let files = self.files.read().expect("MemoryVfs lock poisoned");
        if files.contains_key(&p) {
            return true;
        }
        self.is_directory_inner(&files, &p)
    }

    fn is_directory(&self, path: &str) -> bool {
        let p = norm(path);
        let files = self.files.read().expect("MemoryVfs lock poisoned");
        self.is_directory_inner(&files, &p)
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, VfsError> {
        let p = norm(dir);
        let files = self.files.read().expect("MemoryVfs lock poisoned");
        if !self.is_directory_inner(&files, &p) {
            return Err(VfsError::NotFound);
        }
        let prefix = child_prefix(&p);
        let mut names: Vec<String> = Vec::new();
        for key in files.keys() {
            if let Some(rest) = key.strip_prefix(&prefix) {
                if let Some(first) = rest.split('/').next() {
                    if !first.is_empty() && !names.iter().any(|n| n == first) {
                        names.push(first.to_string());
                    }
                }
            }
        }
        names.sort();
        Ok(names)
    }

    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), VfsError> {
        let p = norm(path);
        if p.is_empty() {
            return Err(VfsError::Io("cannot write the root path".into()));
        }
        self.files
            .write()
            .expect("MemoryVfs lock poisoned")
            .insert(p, data.to_vec());
        Ok(())
    }

    fn delete(&self, path: &str) -> Result<bool, VfsError> {
        let p = norm(path);
        let mut files = self.files.write().expect("MemoryVfs lock poisoned");
        if files.remove(&p).is_some() {
            return Ok(true);
        }
        if self.is_directory_inner(&files, &p) {
            let prefix = child_prefix(&p);
            let empty = !files.keys().any(|k| k.starts_with(&prefix));
            return Ok(empty);
        }
        Ok(false)
    }
}

fn child_prefix(p: &str) -> String {
    if p.is_empty() || p == "/" {
        "/".to_string()
    } else {
        format!("{p}/")
    }
}

impl MemoryVfs {
    fn is_directory_inner(&self, files: &BTreeMap<String, Vec<u8>>, p: &str) -> bool {
        if p.is_empty() || p == "/" {
            return true;
        }
        let prefix = format!("{p}/");
        files.keys().any(|k| k.starts_with(&prefix))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_file_scheme_only() {
        assert_eq!(normalize_resource_path("file:/BDMV/JAR/00001.jar!/menu.bin"), "/BDMV/JAR/00001.jar!/menu.bin");
        assert_eq!(normalize_resource_path("/BDMV/x.bin"), "/BDMV/x.bin");
        assert_eq!(normalize_resource_path("file:file:/x"), "file:/x");
    }

    #[test]
    fn resolve_relative_under_home_with_separator() {
        assert_eq!(resolve_path("/home/x", "data.bin"), "/home/x/data.bin");
        assert_eq!(resolve_path("/home/x/", "data.bin"), "/home/x/data.bin");
        assert_eq!(resolve_path("/home/x", "file:/abs/p.bin"), "/abs/p.bin");
        assert_eq!(resolve_path("", "rel.bin"), "rel.bin");
        assert_eq!(resolve_path("", "/abs.bin"), "/abs.bin");
    }

    #[test]
    fn memory_vfs_basics() {
        let vfs = MemoryVfs::new();
        vfs.insert("/BDMV/JAR/00001.jar", vec![1, 2, 3]);
        vfs.insert("/BDMV/JAR/menu.bin", vec![9]);
        assert_eq!(vfs.read_file("/BDMV/JAR/00001.jar").unwrap(), vec![1, 2, 3]);
        assert!(vfs.exists("/BDMV/JAR/00001.jar"));
        assert!(vfs.is_directory("/BDMV"));
        assert!(vfs.is_directory("/BDMV/JAR"));
        assert!(!vfs.is_directory("/BDMV/JAR/00001.jar"));
        assert!(vfs.is_directory("/"));
        assert_eq!(vfs.list("/BDMV/JAR").unwrap(), vec!["00001.jar", "menu.bin"]);
        assert_eq!(vfs.read_file("/nope").unwrap_err(), VfsError::NotFound);
        assert_eq!(vfs.read_file("/BDMV").unwrap_err(), VfsError::NotFound);
        assert_eq!(vfs.list("/nope").unwrap_err(), VfsError::NotFound);
        assert_eq!(vfs.read_file("//BDMV///JAR//menu.bin").unwrap(), vec![9]);
        vfs.write_file("/out/x.bin", &[7]).unwrap();
        assert_eq!(vfs.read_file("/out/x.bin").unwrap(), vec![7]);
        assert!(vfs.delete("/out/x.bin").unwrap());
        assert!(!vfs.exists("/out/x.bin"));
        assert!(!vfs.delete("/BDMV").unwrap());
        assert!(vfs.delete("/BDMV/JAR/00001.jar").unwrap());
        assert!(vfs.delete("/BDMV/JAR/menu.bin").unwrap());
        assert!(!vfs.is_directory("/BDMV/JAR"));
        assert!(!vfs.delete("/BDMV/JAR").unwrap());
    }

    #[test]
    fn memory_vfs_norm_edges() {
        let vfs = MemoryVfs::new();
        vfs.insert("/a/b", vec![1]);
        assert!(vfs.exists("/a"));
        assert!(vfs.exists("/a/"));
        assert_eq!(vfs.list("/").unwrap(), vec!["a"]);
        assert_eq!(vfs.list("").unwrap(), vec!["a"]);
    }
}
