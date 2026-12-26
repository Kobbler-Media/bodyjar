//! BD-J's persistent storage in a folder of the host's.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use bdj_vm::vfs::{Vfs, VfsError};

/// Paths are relative to the folder.
pub(super) struct HostFolder {
    root: PathBuf,
}

impl HostFolder {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// `None` for paths that would leave the folder.
    fn locate(&self, path: &str) -> Option<PathBuf> {
        let relative = Path::new(path.trim_start_matches('/'));
        let inside = relative.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        inside.then(|| self.root.join(relative))
    }

    fn at(&self, path: &str) -> Result<PathBuf, VfsError> {
        self.locate(path).ok_or(VfsError::NotFound)
    }
}

impl Vfs for HostFolder {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        let path = self.at(path)?;
        if path.is_dir() {
            return Err(VfsError::NotFound);
        }
        fs::read(path).map_err(failure)
    }

    fn exists(&self, path: &str) -> bool {
        self.locate(path).is_some_and(|p| p.exists())
    }

    fn is_directory(&self, path: &str) -> bool {
        self.locate(path).is_some_and(|p| p.is_dir())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, VfsError> {
        let entries = fs::read_dir(self.at(dir)?).map_err(failure)?;
        let mut names: Vec<String> =
            entries.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect();
        names.sort();
        Ok(names)
    }

    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), VfsError> {
        let path = self.at(path)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(failure)?;
        }
        fs::write(path, data).map_err(failure)
    }

    fn delete(&self, path: &str) -> Result<bool, VfsError> {
        let path = self.at(path)?;
        let removed = if path.is_dir() { fs::remove_dir(&path) } else { fs::remove_file(&path) };
        Ok(removed.is_ok())
    }
}

fn failure(e: std::io::Error) -> VfsError {
    match e.kind() {
        ErrorKind::NotFound => VfsError::NotFound,
        _ => VfsError::Io(e.to_string()),
    }
}
