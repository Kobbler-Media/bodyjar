//! The control files of a disc's `BDMV` directory.

mod bdjo;
mod index;
mod movie_object;

pub use bdjo::{
    AccessiblePlaylists, AppCacheItem, AppName, AppProfile, BdjoApp, BdjoFile, KeyInterest, TerminalInfo,
};
pub use index::{
    AppInfo, BdjRef, HdmvRef, IndexFile, IndexTitle, ObjectRef, PlayItem, PlaybackType, Title, TitleAccess,
    TitleKind, TitleSet,
};
pub use movie_object::{HdmvCommand, MovieObject, MovieObjectFile};

use crate::clpi::ClpiClip;
use crate::error::{Error, Result};
use crate::files::DiscFiles;
use crate::mpls::MplsPlaylist;

/// Reads the files of a disc's `BDMV` directory. Nothing is cached.
pub struct Bdmv<'a> {
    files: &'a dyn DiscFiles,
}

impl<'a> Bdmv<'a> {
    pub fn new(files: &'a dyn DiscFiles) -> Self {
        Self { files }
    }

    /// Parses `index.bdmv`, or its backup when it is missing.
    pub fn index(&self) -> Result<IndexFile> {
        IndexFile::parse(&self.read_or_backup("index.bdmv")?)
    }

    /// Parses `MovieObject.bdmv`, or its backup when it is missing.
    pub fn movie_object(&self) -> Result<MovieObjectFile> {
        MovieObjectFile::parse(&self.read_or_backup("MovieObject.bdmv")?)
    }

    /// Parses a BDJO file, named with or without `.bdjo`. Looks in `BDMV/BDJO`, then its backup,
    /// then `BDMV/JAR`, where some authoring tools put it.
    pub fn bdjo(&self, name: &str) -> Result<BdjoFile> {
        let file = with_extension(name, "bdjo")?;
        let data = or_when_missing(self.read_or_backup(&format!("BDJO/{file}")), || {
            self.files.read(&format!("/BDMV/JAR/{file}"))
        });
        BdjoFile::parse(&data?)
    }

    /// Parses a playlist, named with or without `.mpls` (`00800`), or its backup when it is
    /// missing.
    pub fn mpls(&self, name: &str) -> Result<MplsPlaylist> {
        let file = with_extension(name, "mpls")?;
        MplsPlaylist::parse(&self.read_or_backup(&format!("PLAYLIST/{file}"))?)
    }

    /// Parses a clip information file, named with or without `.clpi`, or its backup when it is
    /// missing.
    pub fn clpi(&self, name: &str) -> Result<ClpiClip> {
        let file = with_extension(name, "clpi")?;
        ClpiClip::parse(&self.read_or_backup(&format!("CLIPINF/{file}"))?)
    }

    /// The sorted names of all playlists, without `.mpls`. A disc can have only BD-J titles and no
    /// playlists.
    pub fn playlist_files(&self) -> Result<Vec<String>> {
        let listing = or_when_missing(self.files.list("/BDMV/PLAYLIST"), || {
            self.files.list("/BDMV/BACKUP/PLAYLIST")
        });
        let mut names: Vec<_> = or_when_missing(listing, || Ok(Vec::new()))?
            .iter()
            .filter(|entry| !entry.is_dir)
            .filter_map(|entry| Some(entry.name.to_lowercase().strip_suffix(".mpls")?.to_string()))
            .collect();
        names.sort();
        names.dedup();
        Ok(names)
    }

    fn read_or_backup(&self, file: &str) -> Result<Vec<u8>> {
        or_when_missing(self.files.read(&format!("/BDMV/{file}")), || {
            self.files.read(&format!("/BDMV/BACKUP/{file}"))
        })
    }

    /// First play, top menu and the numbered titles from `index.bdmv`.
    pub fn titles(&self) -> Result<TitleSet> {
        let index = self.index()?;
        Ok(TitleSet {
            app_info: index.app_info.clone(),
            first_play: index.first_play.clone(),
            top_menu: index.top_menu.clone(),
            titles: index
                .titles
                .into_iter()
                .enumerate()
                .map(|(i, t)| Title {
                    number: i as u16 + 1,
                    access: t.access,
                    kind: t.object.into(),
                })
                .collect(),
        })
    }

    /// The BDJO files that first play, the top menu and the titles use. Missing ones are skipped;
    /// one that does not parse is an error.
    pub fn referenced_bdjos(&self) -> Result<Vec<BdjoFile>> {
        let set = self.titles()?;
        let mut names: Vec<String> = Vec::new();
        for item in [&set.first_play, &set.top_menu] {
            if let ObjectRef::Bdj(bdj) = &item.object {
                names.push(bdj.name.clone());
            }
        }
        for t in &set.titles {
            if let TitleKind::Bdj { bdjo_name, .. } = &t.kind {
                names.push(bdjo_name.clone());
            }
        }
        names.sort();
        names.dedup();
        let mut out = Vec::new();
        for name in names {
            match self.bdjo(&name) {
                Ok(b) => out.push(b),
                Err(Error::NotFound(_)) => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}

fn or_when_missing<T>(found: Result<T>, other: impl FnOnce() -> Result<T>) -> Result<T> {
    match found {
        Err(Error::NotFound(_)) => other(),
        found => found,
    }
}

/// The file name for a name with or without its extension. Requiring five alphanumerics keeps paths
/// out of it.
fn with_extension(name: &str, extension: &str) -> Result<String> {
    let base = name.strip_suffix(extension).and_then(|name| name.strip_suffix('.')).unwrap_or(name);
    if base.len() != 5 || !base.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err(Error::format(format!("invalid {extension} file name: {name}")));
    }
    Ok(format!("{base}.{extension}"))
}
