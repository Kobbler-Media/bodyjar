use std::collections::HashMap;
use std::hash::Hash;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use bdj_disc::{Bdmv, ClpiClip, DiscFiles, DiscSource, FolderFiles, MplsPlaylist, UdfImage};

use crate::cache::{CacheConfig, CacheStats, CachedSource};
use crate::error::{Error, Result};
use crate::timeline::{Segment, Timeline};

/// An open disc. Playlists and clip info are parsed once and shared.
pub struct Disc {
    files: Arc<dyn DiscFiles>,
    cache: Option<Arc<CachedSource>>,
    volume_id: Option<String>,
    playlists: Memo<u32, MplsPlaylist>,
    clips: Memo<String, ClpiClip>,
}

type Memo<K, V> = Mutex<HashMap<K, Arc<V>>>;

impl Disc {
    /// Open a disc image. Everything is read through a block cache.
    pub fn open(source: Arc<dyn DiscSource>) -> Result<Self> {
        Self::open_with(source, CacheConfig::default())
    }

    pub fn open_with(source: Arc<dyn DiscSource>, config: CacheConfig) -> Result<Self> {
        let cache = Arc::new(CachedSource::new(source, config)?);
        let image = UdfImage::open(cache.clone())?;
        Ok(Self {
            cache: Some(cache),
            volume_id: Some(image.volume_id().to_string()),
            ..Self::from_files(Arc::new(image))
        })
    }

    /// Open an extracted disc: the folder that contains `BDMV`.
    pub fn open_folder(root: &Path) -> Result<Self> {
        Ok(Self::from_files(Arc::new(FolderFiles::open(root)?)))
    }

    pub fn from_files(files: Arc<dyn DiscFiles>) -> Self {
        Self {
            files,
            cache: None,
            volume_id: None,
            playlists: Memo::default(),
            clips: Memo::default(),
        }
    }

    pub fn files(&self) -> &Arc<dyn DiscFiles> {
        &self.files
    }

    /// The label of a disc opened from an image.
    pub fn volume_id(&self) -> Option<String> {
        self.volume_id.clone()
    }

    /// Traffic so far, for discs opened from an image.
    pub fn cache_stats(&self) -> Option<CacheStats> {
        self.cache.as_ref().map(|c| c.stats())
    }

    /// Every playlist number on the disc, ascending.
    pub fn playlists(&self) -> Result<Vec<u32>> {
        let names = Bdmv::new(&*self.files).playlist_files()?;
        Ok(names
            .iter()
            .filter_map(|name| MplsPlaylist::parse_name(name))
            .collect())
    }

    pub fn playlist(&self, playlist: u32) -> Result<Arc<MplsPlaylist>> {
        memoized(&self.playlists, playlist, || {
            Bdmv::new(&*self.files)
                .mpls(&MplsPlaylist::file_name(playlist))
                .map_err(|e| missing(e, || Error::PlaylistMissing(playlist)))
        })
    }

    pub fn clip(&self, clip_id: &str) -> Result<Arc<ClpiClip>> {
        memoized(&self.clips, clip_id.to_string(), || {
            Bdmv::new(&*self.files)
                .clpi(clip_id)
                .map_err(|e| missing(e, || Error::ClipMissing(clip_id.to_string())))
        })
    }

    /// Lay out a playlist for one zero-based angle.
    pub fn timeline(&self, playlist: u32, angle: u8) -> Result<Timeline> {
        Timeline::build(self, playlist, angle)
    }

    pub(crate) fn open_stream(&self, segment: &Segment) -> Result<Box<dyn DiscSource>> {
        self.files
            .open(&format!("/BDMV/STREAM/{}", segment.file))
            .map_err(|e| missing(e, || Error::ClipMissing(segment.clip_id.clone())))
    }
}

fn missing(error: bdj_disc::Error, or: impl FnOnce() -> Error) -> Error {
    match error {
        bdj_disc::Error::NotFound(_) => or(),
        other => other.into(),
    }
}

/// The lock is not held while loading, so two threads may both load a value;
/// the first one stored wins.
fn memoized<K: Eq + Hash, V>(
    memo: &Memo<K, V>,
    key: K,
    load: impl FnOnce() -> Result<V>,
) -> Result<Arc<V>> {
    let lock = || memo.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(value) = lock().get(&key) {
        return Ok(value.clone());
    }
    let value = Arc::new(load()?);
    Ok(lock().entry(key).or_insert(value).clone())
}
