//! Archives an application keeps in its storage, read through `x.jar!/entry` paths like the
//! disc's own.

use std::sync::{Arc, Mutex};

use bdj_disc::{JarFile, MemorySource};
use bdj_vm::vfs::{Vfs, VfsError};

use crate::discvfs::DiscVfs;

/// The last archive used: a class loader asks for one entry after another.
#[derive(Default)]
pub struct StoredJars(Mutex<Option<(String, Arc<JarFile>)>>);

impl StoredJars {
    /// The archive in `files` a path leads into and the entry's name there; `None` when the
    /// path does not name an archive that exists.
    pub fn find<'p>(
        &self,
        files: &dyn Vfs,
        path: &'p str,
    ) -> Option<(Result<Arc<JarFile>, VfsError>, &'p str)> {
        let (archive, entry) = DiscVfs::split_jar_path(path)?;
        let archive = format!("{archive}.jar");
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((name, jar)) = &*last {
            if *name == archive {
                return Some((Ok(Arc::clone(jar)), entry));
            }
        }
        if !files.exists(&archive) {
            return None;
        }
        let jar = files.read_file(&archive).and_then(|bytes| {
            JarFile::open(Arc::new(MemorySource::new(bytes))).map(Arc::new).map_err(|e| VfsError::Io(e.to_string()))
        });
        if let Ok(jar) = &jar {
            *last = Some((archive, Arc::clone(jar)));
        }
        Some((jar, entry))
    }

    /// Something was written or deleted.
    pub fn forget(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[cfg(test)]
mod tests {
    use bdj_vm::vfs::MemoryVfs;

    use super::*;
    use crate::bluray::vfs::PlatformVfs;

    const JAR: &[u8] = include_bytes!("../../tests/rights/jars/unsigned.jar");

    #[test]
    fn a_stored_archive_opens_like_one_on_the_disc() {
        let files = PlatformVfs::new(Arc::new(MemoryVfs::new()));
        let archive = JarFile::open(Arc::new(MemorySource::new(JAR.to_vec()))).unwrap();
        let is_file = |name: &str| name.contains('/') && !name.ends_with('/');
        let entry = archive.entries().find(|e| is_file(&e.name)).unwrap().name.clone();
        let folder = entry.split_once('/').unwrap().0;
        let inside = |path: &str| format!("/LOCAL/add/on.jar!/{path}");

        assert_eq!(files.read_file(&inside(&entry)), Err(VfsError::NotFound));
        files.write_file("/LOCAL/add/on.jar", JAR).unwrap();
        assert_eq!(files.read_file(&inside(&entry)), Ok(archive.read(&entry).unwrap()));
        assert!(files.exists(&inside(&entry)) && !files.is_directory(&inside(&entry)));
        assert!(files.is_directory(&inside(folder)));
        assert!(files.list(&inside("")).unwrap().contains(&folder.to_string()));
        assert_eq!(files.read_file(&inside("none")), Err(VfsError::NotFound));

        files.write_file("/LOCAL/add/on.jar", b"not an archive").unwrap();
        assert!(matches!(files.read_file(&inside(&entry)), Err(VfsError::Io(_))));
        files.delete("/LOCAL/add/on.jar").unwrap();
        assert_eq!(files.read_file(&inside(&entry)), Err(VfsError::NotFound));
    }
}
