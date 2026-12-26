//! Image storage shared between Java `Image` objects, graphics contexts and the screen.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, VecDeque};
use std::hash::Hasher;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::Instant;

use bdj_vm::vfs::Vfs;
use bdj_vm::Machine;

use crate::awt2d::format::Format;
use crate::awt2d::raster::Raster;

/// Where an image's encoded bytes come from.
pub enum Source {
    /// A file, read by the decoder thread.
    File(Arc<dyn Vfs>, String),
    Bytes(Vec<u8>),
}

impl Source {
    fn read(&self) -> Option<Vec<u8>> {
        match self {
            Source::File(vfs, path) => vfs.read_file(path).ok(),
            Source::Bytes(b) => Some(b.clone()),
        }
    }
}

pub enum Content {
    /// Encoded, not requested (or flushed).
    Unloaded,
    /// Queued on the decoder.
    Loading,
    /// Decoded or created in memory.
    Ready(Raster),
    /// Missing or undecodable.
    Failed,
}

/// One image: the pixels and, for encoded images, their source.
pub struct Pixels {
    content: Mutex<Content>,
    settled: Condvar,
    source: Option<Source>,
    format: Format,
    /// No observer has asked for the image since it was made or flushed.
    unobserved: AtomicBool,
}

impl Pixels {
    pub fn ready(raster: Raster) -> Arc<Pixels> {
        Pixels::formatted(raster, Format::Argb)
    }

    /// An in-memory image that cannot hold every colour.
    pub fn formatted(raster: Raster, format: Format) -> Arc<Pixels> {
        Pixels::new(Content::Ready(raster), None, format, false)
    }

    /// An in-memory image that an application may wait for as if it were loading.
    pub fn produced(raster: Raster) -> Arc<Pixels> {
        Pixels::new(Content::Ready(raster), None, Format::Argb, true)
    }

    /// An encoded image that decodes on demand.
    pub fn encoded(source: Source) -> Arc<Pixels> {
        Pixels::new(Content::Unloaded, Some(source), Format::Argb, true)
    }

    fn new(content: Content, source: Option<Source>, format: Format, unobserved: bool) -> Arc<Pixels> {
        Arc::new(Pixels {
            content: Mutex::new(content),
            settled: Condvar::new(),
            source,
            format,
            unobserved: AtomicBool::new(unobserved),
        })
    }

    /// Whether this is the first observer to ask for the image. It must hear from us even
    /// if the image is there already: decoding starts before anyone asks.
    pub fn is_first_observer(&self) -> bool {
        self.unobserved.swap(false, Ordering::Relaxed)
    }

    /// The content guard.
    pub fn lock(&self) -> MutexGuard<'_, Content> {
        self.content.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn format(&self) -> &Format {
        &self.format
    }

    pub fn is_encoded(&self) -> bool {
        self.source.is_some()
    }

    /// Whether the encoded bytes are there, or none are needed.
    pub fn is_readable(&self) -> bool {
        self.source.as_ref().is_none_or(|s| s.read().is_some())
    }

    /// Whether loading has finished, successfully or not.
    pub fn settled(&self) -> bool {
        matches!(*self.lock(), Content::Ready(_) | Content::Failed)
    }

    pub fn failed(&self) -> bool {
        matches!(*self.lock(), Content::Failed)
    }

    /// Release the pixels; an encoded image decodes again when next used.
    pub fn flush(&self) {
        if self.source.is_some() {
            let mut c = self.lock();
            if matches!(*c, Content::Ready(_)) {
                *c = Content::Unloaded;
                self.unobserved.store(true, Ordering::Relaxed);
            }
        }
    }

    /// Release the pixels for good.
    pub fn dispose(&self) {
        *self.lock() = Content::Failed;
        self.settled.notify_all();
    }

    /// A cheap copy-on-write snapshot of the decoded image.
    pub fn snapshot(&self) -> Option<Raster> {
        match &*self.lock() {
            Content::Ready(r) => Some(Raster::from_pixels(r.width, r.height, r.share())),
            _ => None,
        }
    }

    fn settle(&self, content: Content) {
        let mut c = self.lock();
        if matches!(*c, Content::Loading) {
            *c = content;
        }
        self.settled.notify_all();
    }

    /// Start loading, then block until it settles or the deadline passes. The thread
    /// counts as blocked for the collector meanwhile. Returns whether it settled.
    pub fn wait(
        self: &Arc<Self>,
        machine: &mut Machine,
        decoder: &Decoder,
        deadline: Option<Instant>,
    ) -> bool {
        decoder.request(self);
        if self.settled() {
            return true;
        }
        let gate = machine.stw_gate();
        machine.publish_thread_roots();
        let block = gate.begin_block();
        {
            let mut c = self.lock();
            while matches!(*c, Content::Loading) {
                c = match deadline {
                    None => self.settled.wait(c).unwrap_or_else(|e| e.into_inner()),
                    Some(d) => {
                        let left = d.saturating_duration_since(Instant::now());
                        if left.is_zero() {
                            break;
                        }
                        self.settled.wait_timeout(c, left).unwrap_or_else(|e| e.into_inner()).0
                    }
                };
            }
        }
        drop(block);
        self.settled()
    }
}

/// Decoded buffers kept for reuse once no image refers to them.
const CACHE_BYTES: usize = 48 << 20;

type Buffer = (i32, i32, Arc<Vec<i32>>);

#[derive(Default)]
struct Cache {
    live: HashMap<u64, (i32, i32, Weak<Vec<i32>>)>,
    recent: VecDeque<(u64, Buffer)>,
    bytes: usize,
}

impl Cache {
    fn get(&mut self, key: u64) -> Option<Buffer> {
        let (w, h, px) = self.live.get(&key)?;
        let hit = (*w, *h, px.upgrade()?);
        if let Some(i) = self.recent.iter().position(|(k, _)| *k == key) {
            if let Some(e) = self.recent.remove(i) {
                self.recent.push_back(e);
            }
        }
        Some(hit)
    }

    fn put(&mut self, key: u64, b: Buffer) {
        let size = |b: &Buffer| b.2.len() * 4;
        if size(&b) > CACHE_BYTES / 2 {
            return;
        }
        self.live.retain(|_, v| v.2.strong_count() > 0);
        self.live.insert(key, (b.0, b.1, Arc::downgrade(&b.2)));
        self.bytes += size(&b);
        self.recent.push_back((key, b));
        while self.bytes > CACHE_BYTES {
            let Some((_, old)) = self.recent.pop_front() else { break };
            self.bytes -= size(&old);
        }
    }
}

/// The per-session image decoder: a small worker pool and a decoded-sprite cache.
#[derive(Default)]
pub struct Decoder {
    queue: Mutex<Option<Sender<Arc<Pixels>>>>,
    cache: Arc<Mutex<Cache>>,
}

impl Decoder {
    /// Queue an image unless it is already loading or loaded.
    pub fn request(&self, image: &Arc<Pixels>) {
        {
            let mut c = image.lock();
            if !matches!(*c, Content::Unloaded) {
                return;
            }
            *c = Content::Loading;
        }
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let tx = q.get_or_insert_with(|| self.start());
        if tx.send(Arc::clone(image)).is_err() {
            image.settle(Content::Failed);
        }
    }

    fn start(&self) -> Sender<Arc<Pixels>> {
        let (tx, rx) = channel();
        let rx = Arc::new(Mutex::new(rx));
        let workers = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4));
        for _ in 0..workers {
            let (rx, cache) = (Arc::clone(&rx), Arc::clone(&self.cache));
            std::thread::spawn(move || work(&rx, &cache));
        }
        tx
    }
}

fn work(rx: &Mutex<Receiver<Arc<Pixels>>>, cache: &Mutex<Cache>) {
    loop {
        let job = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
        let Ok(image) = job else { return };
        // A hostile image must not take the worker down with the waiting application.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load(&image, cache)));
        image.settle(match result {
            Ok(Some(r)) => Content::Ready(r),
            _ => Content::Failed,
        });
    }
}

fn load(image: &Pixels, cache: &Mutex<Cache>) -> Option<Raster> {
    let bytes = image.source.as_ref()?.read()?;
    let mut hasher = DefaultHasher::new();
    hasher.write(&bytes);
    let key = hasher.finish();
    let hit = cache.lock().unwrap_or_else(|e| e.into_inner()).get(key);
    if let Some((w, h, px)) = hit {
        return Some(Raster::from_pixels(w, h, px));
    }
    let bitmap = bdj_graphics::image::decode(&bytes).ok()?;
    let (w, h) = (i32::try_from(bitmap.width()).ok()?, i32::try_from(bitmap.height()).ok()?);
    let px = Arc::new(bitmap.into_pixels());
    cache.lock().unwrap_or_else(|e| e.into_inner()).put(key, (w, h, Arc::clone(&px)));
    Some(Raster::from_pixels(w, h, px))
}
