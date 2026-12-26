//! The disc as a [`Vfs`]: plain files from the disc's file system and `x.jar!/entry` paths from
//! inside its archives. A read or format error is never reported as [`VfsError::NotFound`].
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use bdj_disc::{DiscFiles, DiscSource, Error, JarFile, UdfImage};
use bdj_vm::vfs::{Vfs, VfsError};

/// Separates an archive's path from an entry name, as in `/BDMV/JAR/00001.jar!/menu.bin`.
pub const JAR_INFIX: &str = ".jar!/";

const JAR_ID_LEN: usize = 5;

/// Where the disc's file system stands: an image not tried yet, opened, or
/// failed to open (remembered so that not every call parses it again).
enum FilesState {
    Unattempted(Arc<dyn DiscSource>),
    Opened(Arc<dyn DiscFiles>),
    Failed(String),
}

/// A [`Vfs`] over a [`UdfImage`] and the [`JarFile`]s on it. Archives open on first use, or the
/// host registers them.
///
/// ```no_run
/// # use std::sync::Arc;
/// # use std::path::Path;
/// # fn main() -> bdj_disc::Result<()> {
/// let source = Arc::new(bdj_disc::LocalDiscSource::open(Path::new("disc.iso"))?);
/// let vfs = bdj_platform::DiscVfs::new(source.clone());
/// // The host may register archives it has already opened.
/// let udf = Arc::new(bdj_disc::UdfImage::open(source)?);
/// let jar = Arc::new(bdj_disc::JarFile::from_disc(&udf, "/BDMV/JAR/00001.jar")?);
/// vfs.register_jar("/BDMV/JAR/00001.jar", jar);
/// # Ok(())
/// # }
/// ```
pub struct DiscVfs {
    files: RwLock<FilesState>,
    /// Open archives by disc path (`/BDMV/JAR/00001.jar`) or by number (`00001`).
    jars: RwLock<BTreeMap<String, Arc<JarFile>>>,
}

impl DiscVfs {
    /// An adapter over an image, which is opened on first use. If it is not a UDF image, only
    /// registered archives can be read.
    pub fn new(source: Arc<dyn DiscSource>) -> Self {
        Self::with_state(FilesState::Unattempted(source))
    }

    /// An adapter over an open disc: an image or an extracted folder.
    pub fn over(files: Arc<dyn DiscFiles>) -> Self {
        Self::with_state(FilesState::Opened(files))
    }

    fn with_state(files: FilesState) -> Self {
        Self { files: RwLock::new(files), jars: RwLock::new(BTreeMap::new()) }
    }

    /// Add an open archive under its disc path or its five-digit number.
    pub fn register_jar(&self, key: &str, jar: Arc<JarFile>) {
        self.jars
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_string(), jar);
    }

    /// The disc's files, opening an image on first use. `None` when the
    /// source is not a UDF image.
    fn files(&self) -> Option<Arc<dyn DiscFiles>> {
        if let FilesState::Opened(files) = &*self.files.read().unwrap_or_else(|e| e.into_inner()) {
            return Some(files.clone());
        }
        let mut state = self.files.write().unwrap_or_else(|e| e.into_inner());
        if let FilesState::Unattempted(source) = &*state {
            *state = match UdfImage::open(source.clone()) {
                Ok(image) => FilesState::Opened(Arc::new(image)),
                Err(e) => FilesState::Failed(e.to_string()),
            };
        }
        match &*state {
            FilesState::Opened(files) => Some(files.clone()),
            _ => None,
        }
    }

    fn no_udf_error(&self) -> VfsError {
        match &*self.files.read().unwrap_or_else(|e| e.into_inner()) {
            FilesState::Failed(what) => VfsError::Io(format!("no UDF layer: {what}")),
            _ => VfsError::Io("no UDF layer on this source".into()),
        }
    }

    /// Split at the first `.jar!/` into the archive's path without `.jar` and the entry name.
    pub(crate) fn split_jar_path(path: &str) -> Option<(&str, &str)> {
        let (jar, entry) = path
            .split_once(JAR_INFIX)
            .or_else(|| path.strip_suffix(JAR_INFIX.trim_end_matches('/')).map(|jar| (jar, "")))?;
        (!jar.is_empty()).then_some((jar, entry))
    }

    /// The five digits before `.jar`, or an empty string when they are not digits. The path comes
    /// from an application, so the cut may fall inside a character.
    fn jar_id(jar_part: &str) -> Option<&str> {
        let id = jar_part.get(jar_part.len().checked_sub(JAR_ID_LEN)?..)?;
        id.bytes().all(|b| b.is_ascii_digit()).then_some(id)
    }

    /// Find an archive among the registered ones, then on the disc, by path first and by number
    /// second. The number finds an archive whose path points into a libbluray cache folder. An
    /// error other than "not found" is returned if no later candidate opens.
    fn resolve_jar(&self, jar_part: &str) -> Result<Arc<JarFile>, VfsError> {
        let literal = format!("{jar_part}.jar");
        let id = Self::jar_id(jar_part);
        let mut remembered: Option<String> = None;

        for key in std::iter::once(literal.as_str()).chain(id) {
            if let Ok(guard) = self.jars.read() {
                if let Some(jar) = guard.get(key) {
                    return Ok(jar.clone());
                }
            }
        }

        let files = match self.files() {
            Some(files) => files,
            None => return Err(self.no_udf_error()),
        };
        let mut candidates = vec![literal.as_str()];
        let mount_layout;
        if let Some(id) = id {
            mount_layout = format!("/BDMV/JAR/{id}.jar");
            candidates.push(&mount_layout);
        }
        for cand in &candidates {
            match JarFile::from_disc(&*files, cand) {
                Ok(jar) => {
                    let jar = Arc::new(jar);
                    self.register_jar(cand, jar.clone());
                    if let Some(id) = id {
                        self.register_jar(id, jar.clone());
                    }
                    return Ok(jar);
                }
                Err(Error::NotFound(_)) => continue,
                Err(e) => {
                    if remembered.is_none() {
                        remembered = Some(e.to_string());
                    }
                }
            }
        }

        if let Some(what) = remembered {
            Err(VfsError::Io(what))
        } else {
            Err(VfsError::NotFound)
        }
    }

    /// The names directly below a directory in an archive, sorted; an empty `entry` is the root.
    pub(crate) fn jar_children(jar: &JarFile, entry: &str) -> Vec<String> {
        let trimmed = entry.trim_end_matches('/');
        let prefix = if trimmed.is_empty() {
            String::new()
        } else {
            format!("{trimmed}/")
        };
        let mut names: Vec<String> = Vec::new();
        for e in jar.entries() {
            if let Some(rest) = e.name.strip_prefix(&prefix) {
                if let Some(first) = rest.split('/').next() {
                    if !first.is_empty() && !names.iter().any(|n| n == first) {
                        names.push(first.to_string());
                    }
                }
            }
        }
        names.sort();
        names
    }

    /// Whether an archive has a file or directory; directories need no entry of their own.
    pub(crate) fn jar_has(jar: &JarFile, entry: &str) -> bool {
        if entry.is_empty() {
            return true;
        }
        let trimmed = entry.trim_end_matches('/');
        if jar.find(trimmed).is_some() {
            return true;
        }
        let prefix = format!("{trimmed}/");
        jar.entries().any(|e| e.name.starts_with(&prefix))
    }

    /// Whether a path in an archive is a directory. A name that is both a file and a prefix counts
    /// as one, as in `MemoryVfs`.
    pub(crate) fn jar_is_dir(jar: &JarFile, entry: &str) -> bool {
        let trimmed = entry.trim_end_matches('/');
        if trimmed.is_empty() {
            return true;
        }
        if let Some(e) = jar.find(trimmed) {
            if e.is_dir() {
                return true;
            }
        }
        let prefix = format!("{trimmed}/");
        jar.entries().any(|e| e.name.starts_with(&prefix))
    }
}

impl Vfs for DiscVfs {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        if let Some((jar_part, entry)) = Self::split_jar_path(path) {
            let jar = self.resolve_jar(jar_part)?;
            if let Some(e) = jar.find(entry) {
                if e.is_dir() {
                    return Err(VfsError::NotFound);
                }
            }
            jar.read(entry).map_err(map_disc_err)
        } else {
            match self.files() {
                Some(files) => files.read(path).map_err(map_disc_err),
                None => Err(self.no_udf_error()),
            }
        }
    }

    fn exists(&self, path: &str) -> bool {
        if let Some((jar_part, entry)) = Self::split_jar_path(path) {
            match self.resolve_jar(jar_part) {
                Ok(jar) => Self::jar_has(&jar, entry),
                Err(_) => false,
            }
        } else {
            match self.files() {
                Some(files) => files.open(path).is_ok() || files.list(path).is_ok(),
                None => false,
            }
        }
    }

    fn is_directory(&self, path: &str) -> bool {
        if let Some((jar_part, entry)) = Self::split_jar_path(path) {
            match self.resolve_jar(jar_part) {
                Ok(jar) => Self::jar_is_dir(&jar, entry),
                Err(_) => false,
            }
        } else {
            match self.files() {
                Some(files) => files.list(path).is_ok(),
                None => false,
            }
        }
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, VfsError> {
        if let Some((jar_part, entry)) = Self::split_jar_path(dir) {
            let jar = self.resolve_jar(jar_part)?;
            if !Self::jar_is_dir(&jar, entry) {
                return Err(VfsError::NotFound);
            }
            Ok(Self::jar_children(&jar, entry))
        } else {
            match self.files() {
                Some(files) => {
                    let entries = files.list(dir).map_err(map_disc_err)?;
                    // The disc lists entries in its own order; `Vfs::list` promises sorted names.
                    let mut names: Vec<String> =
                        entries.into_iter().map(|e| e.name).collect();
                    names.sort();
                    names.dedup();
                    Ok(names)
                }
                None => Err(self.no_udf_error()),
            }
        }
    }

    fn write_file(&self, _path: &str, _data: &[u8]) -> Result<(), VfsError> {
        Err(VfsError::Unsupported(
            "the disc is read-only",
        ))
    }

    fn delete(&self, _path: &str) -> Result<bool, VfsError> {
        Err(VfsError::Unsupported(
            "the disc is read-only",
        ))
    }
}

/// Only a missing file may look missing to Java; other errors stay I/O errors.
pub(crate) fn map_disc_err(e: Error) -> VfsError {
    match e {
        Error::NotFound(_) => VfsError::NotFound,
        other => VfsError::Io(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bdj_disc::MemorySource;
    use bdj_vm::vfs::MemoryVfs;

    /// The same archive as the fixture file `jarbytes/00001.jar`.
    fn fixture_jar() -> Arc<JarFile> {
        let bytes: &[u8] =
            include_bytes!("../../bdj-vm/tests/fixtures/jarbytes/00001.jar");
        Arc::new(
            JarFile::open(Arc::new(MemorySource::new(bytes.to_vec())))
                .expect("the committed fixture jar must be a valid JAR"),
        )
    }

    fn adapter() -> DiscVfs {
        DiscVfs::new(Arc::new(MemorySource::new(Vec::new())))
    }

    #[test]
    fn splits_the_infix_libbluray_style() {
        assert_eq!(
            DiscVfs::split_jar_path("/BDMV/JAR/00001.jar!/menu.bin"),
            Some(("/BDMV/JAR/00001", "menu.bin"))
        );
        assert_eq!(DiscVfs::split_jar_path(".jar!/x"), None);
        assert_eq!(DiscVfs::split_jar_path("/BDMV/index.bdmv"), None);
        assert_eq!(
            DiscVfs::split_jar_path("/a.jar!/b.jar!/c"),
            Some(("/a", "b.jar!/c"))
        );
        assert_eq!(DiscVfs::split_jar_path("/BDMV/JAR/00001.jar!"), Some(("/BDMV/JAR/00001", "")));
    }

    #[test]
    fn jar_id_is_five_digits_only() {
        assert_eq!(DiscVfs::jar_id("/BDMV/JAR/00001"), Some("00001"));
        for path in ["/x/abcde", "/abc", "/aa😀é", "ééabc"] {
            assert_eq!(DiscVfs::jar_id(path), None, "{path}");
        }
    }

    struct OneJar;

    impl DiscFiles for OneJar {
        fn open(&self, path: &str) -> bdj_disc::Result<Box<dyn DiscSource>> {
            if path != "/x/first.jar" {
                return Err(Error::NotFound(path.to_string()));
            }
            let bytes = include_bytes!("../../bdj-vm/tests/fixtures/jarbytes/00001.jar");
            Ok(Box::new(MemorySource::new(bytes.to_vec())))
        }

        fn list(&self, dir: &str) -> bdj_disc::Result<Vec<bdj_disc::DirEntry>> {
            Err(Error::NotFound(dir.to_string()))
        }
    }

    #[test]
    fn a_jar_without_a_number_does_not_stand_for_another() {
        let vfs = DiscVfs::over(Arc::new(OneJar));
        assert!(vfs.exists("/x/first.jar!/menu.bin"));
        assert_eq!(vfs.read_file("/x/other.jar!/menu.bin"), Err(VfsError::NotFound));
    }

    #[test]
    fn hostile_char_boundary_paths_never_panic() {
        let vfs = adapter();
        vfs.register_jar("/j/1.jar", fixture_jar());
        assert!(matches!(
            vfs.read_file("/aa😀é.jar!/x"),
            Err(VfsError::Io(_))
        ));
        assert!(!vfs.exists("/aa😀é.jar!/x"));
        assert!(!vfs.is_directory("/aa😀é.jar!/x"));
        assert_eq!(vfs.read_file("/j/1.jar!/menu.bin").unwrap(), vec![7, 8, 9]);
    }

    #[test]
    fn registered_jar_serves_entries() {
        let vfs = adapter();
        vfs.register_jar("/BDMV/JAR/00001.jar", fixture_jar());
        assert_eq!(
            vfs.read_file("/BDMV/JAR/00001.jar!/menu.bin").unwrap(),
            vec![7, 8, 9]
        );
        assert!(vfs.exists("/BDMV/JAR/00001.jar!/menu.bin"));
        assert!(vfs.exists("/BDMV/JAR/00001.jar!/data/hello.txt"));
        assert!(vfs.is_directory("/BDMV/JAR/00001.jar!/data"));
        assert!(vfs.is_directory("/BDMV/JAR/00001.jar!/"));
        assert!(!vfs.exists("/BDMV/JAR/00001.jar!/nope.bin"));
        assert_eq!(
            vfs.read_file("/BDMV/JAR/00001.jar!/nope.bin"),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            vfs.read_file("/BDMV/JAR/00001.jar!/data/"),
            Err(VfsError::NotFound)
        );
        assert!(!vfs.is_directory("/BDMV/JAR/00001.jar!/menu.bin"));
        assert_eq!(
            vfs.list("/BDMV/JAR/00001.jar!/menu.bin"),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn jar_id_key_and_cache_prefix_fallback() {
        let vfs = adapter();
        vfs.register_jar("00001", fixture_jar());
        assert_eq!(
            vfs.read_file("/tmp/libbluray-bdj-cache/100d22e5/VFSCache/BDMV/JAR/00001.jar!/menu.bin")
                .unwrap(),
            vec![7, 8, 9]
        );
        assert!(matches!(
            vfs.read_file("/BDMV/JAR/99999.jar!/menu.bin"),
            Err(VfsError::Io(_))
        ));
        assert!(!vfs.exists("/BDMV/JAR/99999.jar!/menu.bin"));
    }

    #[test]
    fn jar_listing_is_child_names() {
        let vfs = adapter();
        vfs.register_jar("/j/1.jar", fixture_jar());
        assert_eq!(
            vfs.list("/j/1.jar!/").unwrap(),
            vec!["data".to_string(), "menu.bin".to_string()]
        );
        assert_eq!(vfs.list("/j/1.jar!/data").unwrap(), vec!["hello.txt"]);
        assert_eq!(vfs.list("/j/1.jar!/nope"), Err(VfsError::NotFound));
        assert_eq!(vfs.list("/j/1.jar!/data/").unwrap(), vec!["hello.txt"]);
        assert_eq!(
            vfs.list("/j/1.jar!/").unwrap(),
            vec!["data".to_string(), "menu.bin".to_string()]
        );
    }

    #[test]
    fn disc_is_read_only() {
        let vfs = adapter();
        assert!(matches!(
            vfs.write_file("/x", b"y"),
            Err(VfsError::Unsupported(_))
        ));
        assert!(matches!(vfs.delete("/x"), Err(VfsError::Unsupported(_))));
    }

    #[test]
    fn plain_paths_need_a_udf_layer_and_fail_as_io() {
        // An empty source is not a UDF image.
        let vfs = adapter();
        assert!(matches!(vfs.read_file("/BDMV/index.bdmv"), Err(VfsError::Io(_))));
        assert!(!vfs.exists("/BDMV/index.bdmv"));
        assert!(matches!(vfs.list("/"), Err(VfsError::Io(_))));
    }

    #[test]
    fn vfs_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<DiscVfs>();
        let vfs = Arc::new(adapter());
        vfs.register_jar("/j/1.jar", fixture_jar());
        let shared = vfs.clone();
        std::thread::spawn(move || {
            assert!(shared.exists("/j/1.jar!/menu.bin"));
        })
        .join()
        .unwrap();
    }

    #[test]
    fn memory_vfs_has_no_jar_knowledge() {
        let bytes: &[u8] =
            include_bytes!("../../bdj-vm/tests/fixtures/jarbytes/00001.jar");
        let vfs = MemoryVfs::new();
        vfs.insert("/j/1.jar", bytes.to_vec());
        assert_eq!(
            vfs.read_file("/j/1.jar!/menu.bin"),
            Err(VfsError::NotFound)
        );
        assert!(!vfs.exists("/j/1.jar!/menu.bin"));
        assert_eq!(vfs.read_file("/j/1.jar").unwrap(), bytes);
    }
}