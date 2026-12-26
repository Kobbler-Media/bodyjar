//! A block cache with read-ahead, sized for sources where every read is a
//! network round trip.

mod read_ahead;
mod store;

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use bdj_disc::DiscSource;

use self::read_ahead::ReadAhead;
use self::store::{Lookup, Store};
use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy)]
pub struct CacheConfig {
    /// Bytes per block: the smallest read issued.
    pub block: usize,
    /// Bytes held in memory.
    pub capacity: usize,
    /// How far ahead of a sequential reader to fetch, in bytes. Zero turns
    /// read-ahead off.
    pub read_ahead: usize,
    /// Read-ahead requests in flight at once.
    pub workers: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            block: 128 << 10,
            capacity: 32 << 20,
            read_ahead: 6 << 20,
            workers: 2,
        }
    }
}

/// What the cache asked of the source underneath.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub requests: u64,
    pub bytes: u64,
}

/// The largest single read, in blocks.
const MAX_FETCH: u64 = 8;

/// A caching [`DiscSource`]. Concurrent readers of the same block share one
/// fetch, and reads of different blocks do not wait for each other.
pub struct CachedSource {
    shared: Arc<Shared>,
}

struct Shared {
    source: Arc<dyn DiscSource>,
    len: u64,
    block: u64,
    state: Mutex<State>,
    loaded: Condvar,
    work: Condvar,
    requests: AtomicU64,
    bytes: AtomicU64,
}

struct State {
    store: Store,
    ahead: ReadAhead,
    closed: bool,
}

impl CachedSource {
    pub fn new(source: Arc<dyn DiscSource>, config: CacheConfig) -> Result<Self> {
        let len = source.len();
        if len == 0 {
            return Err(Error::UnknownSize);
        }
        let block = config.block.max(1) as u64;
        let blocks = (config.capacity as u64 / block).max(2 * MAX_FETCH) as usize;
        let shared = Arc::new(Shared {
            source,
            len,
            block,
            state: Mutex::new(State {
                store: Store::new(blocks),
                ahead: ReadAhead::new(config.read_ahead as u64 / block, len.div_ceil(block)),
                closed: false,
            }),
            loaded: Condvar::new(),
            work: Condvar::new(),
            requests: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
        });
        for _ in 0..config.workers {
            let worker = shared.clone();
            // Where threads are unavailable the cache still works, unassisted.
            let _ = std::thread::Builder::new()
                .name("disc-read-ahead".into())
                .spawn(move || worker.run_read_ahead());
        }
        Ok(Self { shared })
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            requests: self.shared.requests.load(Ordering::Relaxed),
            bytes: self.shared.bytes.load(Ordering::Relaxed),
        }
    }
}

impl Drop for CachedSource {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.work.notify_all();
    }
}

impl DiscSource for CachedSource {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> bdj_disc::Result<()> {
        let shared = &self.shared;
        let end = offset.checked_add(buf.len() as u64);
        if end.is_none_or(|end| end > shared.len) {
            return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
        }
        let mut done = 0;
        while done < buf.len() {
            let at = offset + done as u64;
            let index = at / shared.block;
            let last = (offset + buf.len() as u64 - 1) / shared.block;
            let data = shared.block_data(index, last.min(index + MAX_FETCH - 1))?;
            let from = (at % shared.block) as usize;
            let n = (data.len() - from).min(buf.len() - done);
            buf[done..done + n].copy_from_slice(&data[from..from + n]);
            done += n;
        }
        Ok(())
    }

    fn len(&self) -> u64 {
        self.shared.len
    }
}

impl Shared {
    /// A panicking reader leaves the state consistent, so its poison is moot.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Block `index`; on a miss, everything missing up to `last` is fetched
    /// with it.
    fn block_data(&self, index: u64, last: u64) -> bdj_disc::Result<Arc<[u8]>> {
        let mut state = self.lock();
        if state.ahead.touch(index) {
            self.work.notify_all();
        }
        loop {
            match state.store.get(index) {
                Lookup::Ready(data) => return Ok(data),
                Lookup::Loading => {
                    state = self
                        .loaded
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Lookup::Missing => {
                    let run = state.store.claim(index..last + 1);
                    let streamed = state.ahead.is_streaming(index);
                    drop(state);
                    self.fetch(run, streamed)?;
                    state = self.lock();
                }
            }
        }
    }

    /// Fetch claimed blocks, releasing the claim however the read ends.
    fn fetch(&self, run: Range<u64>, streamed: bool) -> bdj_disc::Result<()> {
        struct Claim<'a>(&'a Shared, Range<u64>);
        impl Drop for Claim<'_> {
            fn drop(&mut self) {
                self.0.lock().store.release(self.1.clone());
                self.0.loaded.notify_all();
            }
        }
        let claim = Claim(self, run.clone());
        let start = run.start * self.block;
        let end = (run.end * self.block).min(self.len);
        let mut data = vec![0; (end - start) as usize];
        self.requests.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(end - start, Ordering::Relaxed);
        self.source.read_at(start, &mut data)?;
        let mut state = self.lock();
        for (index, block) in run.zip(data.chunks(self.block as usize)) {
            state.store.insert(index, block.into(), streamed);
        }
        drop(state);
        drop(claim);
        Ok(())
    }

    fn run_read_ahead(&self) {
        let mut state = self.lock();
        while !state.closed {
            let Some(wanted) = state.ahead.next(MAX_FETCH) else {
                state = self
                    .work
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            let missing = wanted
                .clone()
                .find(|&i| matches!(state.store.get(i), Lookup::Missing));
            let Some(first) = missing else {
                continue;
            };
            let run = state.store.claim(first..wanted.end);
            state.ahead.put_back(run.end..wanted.end);
            drop(state);
            // A failure here surfaces when the reader arrives and retries.
            let _ = self.fetch(run, true);
            state = self.lock();
        }
    }
}
