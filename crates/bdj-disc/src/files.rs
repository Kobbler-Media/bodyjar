//! File access by path, over a UDF image or an extracted disc folder.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::source::{DiscSource, LocalDiscSource};
use crate::udf::{DirEntry, UdfImage};

/// The files of a disc. Paths are absolute, separated by `/`, and ignore case.
pub trait DiscFiles: Send + Sync {
    fn open(&self, path: &str) -> Result<Box<dyn DiscSource>>;

    fn list(&self, dir: &str) -> Result<Vec<DirEntry>>;

    fn read(&self, path: &str) -> Result<Vec<u8>> {
        let file = self.open(path)?;
        let mut data = vec![0; file.len() as usize];
        file.read_at(0, &mut data)?;
        Ok(data)
    }
}

impl DiscFiles for UdfImage {
    fn open(&self, path: &str) -> Result<Box<dyn DiscSource>> {
        Ok(Box::new(self.open_file(path)?))
    }

    fn list(&self, dir: &str) -> Result<Vec<DirEntry>> {
        UdfImage::list(self, dir)
    }
}

impl<T: DiscFiles + ?Sized> DiscFiles for Arc<T> {
    fn open(&self, path: &str) -> Result<Box<dyn DiscSource>> {
        (**self).open(path)
    }

    fn list(&self, dir: &str) -> Result<Vec<DirEntry>> {
        (**self).list(dir)
    }
}

/// A disc copied out to a local folder: the directory that contains `BDMV`.
pub struct FolderFiles {
    root: PathBuf,
}

impl FolderFiles {
    /// Open `root`, which must contain a `BDMV` directory.
    pub fn open(root: &Path) -> Result<Self> {
        let folder = Self {
            root: root.to_path_buf(),
        };
        match folder.resolve("/BDMV")?.is_dir() {
            true => Ok(folder),
            false => Err(Error::NotFound("/BDMV".into())),
        }
    }

    fn resolve(&self, path: &str) -> Result<PathBuf> {
        let missing = || Error::NotFound(path.to_string());
        let mut at = self.root.clone();
        for part in path.split('/').filter(|p| !p.is_empty()) {
            let exact = at.join(part);
            // Only names from the listing are followed, so `..` cannot leave the folder.
            let mut fallback = None;
            for entry in std::fs::read_dir(&at).map_err(|_| missing())? {
                let entry = entry?;
                if entry.path() == exact {
                    fallback = Some(exact);
                    break;
                }
                if entry
                    .file_name()
                    .to_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(part))
                {
                    fallback = Some(entry.path());
                }
            }
            at = fallback.ok_or_else(missing)?;
        }
        Ok(at)
    }
}

impl DiscFiles for FolderFiles {
    fn open(&self, path: &str) -> Result<Box<dyn DiscSource>> {
        let resolved = self.resolve(path)?;
        if resolved.is_dir() {
            return Err(Error::NotFound(path.to_string()));
        }
        Ok(Box::new(LocalDiscSource::open(&resolved)?))
    }

    fn list(&self, dir: &str) -> Result<Vec<DirEntry>> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(self.resolve(dir)?)? {
            let entry = entry?;
            let metadata = std::fs::metadata(entry.path())?;
            entries.push(DirEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                size: metadata.len(),
                is_dir: metadata.is_dir(),
            });
        }
        Ok(entries)
    }
}
