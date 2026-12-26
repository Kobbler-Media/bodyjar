//! What the manager reads from a disc: its index, movie objects, BDJOs
//! and the class files an app's classpath names.

use std::sync::Arc;

use bdj_disc::bdmv::{Bdmv, BdjoFile, IndexFile, MovieObjectFile};
use bdj_disc::{DiscFiles, JarFile};
use bdj_hdmv::registers::RegisterFile;

/// An app classpath entry's class files, by internal name.
pub type ClassFiles = Vec<(String, Vec<u8>)>;

/// The disc a title manager runs. Reads happen on a worker thread.
pub trait TitleSource: Send + Sync {
    fn index(&self) -> &IndexFile;
    fn movie_objects(&self) -> Result<MovieObjectFile, String>;
    /// One BDJO by its five-character name.
    fn bdjo(&self, name: &str) -> Result<BdjoFile, String>;
    /// The classes of one `BDMV/JAR` entry, by its five-character name.
    fn class_files(&self, entry: &str) -> Result<ClassFiles, String>;
    /// The registers a movie object that only picks a BD-J title starts from.
    fn registers(&self) -> RegisterFile {
        RegisterFile::new()
    }
}

/// A [`TitleSource`] over an open disc: an image or an extracted folder.
pub struct DiscTitles {
    files: Arc<dyn DiscFiles>,
    index: IndexFile,
}

impl DiscTitles {
    /// The titles `index` lists, read from the disc it came from.
    pub fn with_index(files: Arc<dyn DiscFiles>, index: IndexFile) -> DiscTitles {
        DiscTitles { files, index }
    }

    fn jar_classes(&self, path: &str) -> Result<ClassFiles, String> {
        let jar = JarFile::from_disc(&*self.files, path).map_err(|e| format!("{path}: {e}"))?;
        jar.entries()
            .filter_map(|entry| {
                let name = entry.name.strip_suffix(".class")?;
                Some(
                    jar.read_entry(entry)
                        .map(|bytes| (name.to_string(), bytes))
                        .map_err(|e| format!("{path}: {}: {e}", entry.name)),
                )
            })
            .collect()
    }

    fn directory_classes(&self, root: &str) -> Result<ClassFiles, String> {
        let mut classes = Vec::new();
        let mut pending = vec![String::new()];
        while let Some(package) = pending.pop() {
            let dir = format!("{root}/{package}");
            let entries = self
                .files
                .list(dir.trim_end_matches('/'))
                .map_err(|e| format!("{dir}: {e}"))?;
            for entry in entries {
                if entry.is_dir {
                    pending.push(format!("{package}{}/", entry.name));
                } else if let Some(name) = entry.name.strip_suffix(".class") {
                    let path = format!("{dir}{}", entry.name);
                    let bytes = self.files.read(&path).map_err(|e| format!("{path}: {e}"))?;
                    classes.push((format!("{package}{name}"), bytes));
                }
            }
        }
        Ok(classes)
    }
}

impl TitleSource for DiscTitles {
    fn index(&self) -> &IndexFile {
        &self.index
    }

    fn movie_objects(&self) -> Result<MovieObjectFile, String> {
        Bdmv::new(&*self.files).movie_object().map_err(|e| e.to_string())
    }

    fn bdjo(&self, name: &str) -> Result<BdjoFile, String> {
        Bdmv::new(&*self.files).bdjo(name).map_err(|e| e.to_string())
    }

    fn class_files(&self, entry: &str) -> Result<ClassFiles, String> {
        self.jar_classes(&format!("/BDMV/JAR/{entry}.jar"))
            .or_else(|jar_error| {
                self.directory_classes(&format!("/BDMV/JAR/{entry}"))
                    .map_err(|_| jar_error)
            })
    }
}
