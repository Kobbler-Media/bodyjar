use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

use bdj_disc::DiscSource;
use bdj_player::{CacheConfig, CachedSource, Error};

const BLOCK: usize = 1024;

/// A source whose bytes are a function of their offset, logging every read.
struct Pattern {
    len: u64,
    reads: Mutex<Vec<(u64, usize)>>,
    delay: Duration,
    fail: AtomicBool,
}

impl Pattern {
    fn new(len: u64, delay_ms: u64) -> Arc<Self> {
        let delay = Duration::from_millis(delay_ms);
        Arc::new(Self {
            len,
            reads: Mutex::default(),
            delay,
            fail: AtomicBool::new(false),
        })
    }

    fn reads(&self) -> usize {
        self.reads.lock().unwrap().len()
    }
}

fn byte(offset: u64) -> u8 {
    (offset ^ offset >> 8 ^ offset >> 16) as u8
}

impl DiscSource for Pattern {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> bdj_disc::Result<()> {
        self.reads.lock().unwrap().push((offset, buf.len()));
        std::thread::sleep(self.delay);
        if self.fail.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("unplugged").into());
        }
        assert!(offset + buf.len() as u64 <= self.len);
        buf.iter_mut()
            .zip(offset..)
            .for_each(|(b, at)| *b = byte(at));
        Ok(())
    }

    fn len(&self) -> u64 {
        self.len
    }
}

fn cache(source: &Arc<Pattern>, blocks: usize, read_ahead: usize) -> CachedSource {
    let config = CacheConfig {
        block: BLOCK,
        capacity: blocks * BLOCK,
        read_ahead: read_ahead * BLOCK,
        workers: 2,
    };
    CachedSource::new(source.clone(), config).unwrap()
}

fn check(cache: &CachedSource, offset: u64, len: usize) {
    let mut buf = vec![0; len];
    cache.read_at(offset, &mut buf).unwrap();
    assert!(
        buf.iter().zip(offset..).all(|(b, at)| *b == byte(at)),
        "{len} bytes at {offset}"
    );
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn any_range_reads_correctly() {
    let source = Pattern::new(50 * 1024 + 77, 0);
    let cache = cache(&source, 16, 4);
    for (offset, len) in [
        (0, 1),
        (1000, 100),
        (0, 50 * 1024 + 77),
        (51_276, 1),
        (3000, 20_000),
        (51_277, 0),
    ] {
        check(&cache, offset, len);
    }
    assert!(cache.read_at(51_270, &mut [0; 8]).is_err());
    assert!(cache.read_at(u64::MAX, &mut [0; 8]).is_err());
}

#[test]
fn small_neighbouring_reads_share_one_request() {
    let source = Pattern::new(1 << 20, 0);
    let cache = cache(&source, 16, 0);
    for offset in 0..100 {
        check(&cache, offset * 10, 10);
    }
    assert_eq!(cache.stats().requests, 1);
    check(&cache, 0, 8 * BLOCK);
    assert_eq!(
        cache.stats().requests,
        2,
        "the missing blocks come together"
    );
}

#[test]
fn concurrent_readers_share_fetches() {
    let source = Pattern::new(1 << 20, 20);
    let cache = Arc::new(cache(&source, 64, 0));
    let barrier = Arc::new(Barrier::new(8));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let (cache, barrier) = (cache.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                check(&cache, 100, 500);
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());
    assert_eq!(source.reads(), 1);
}

#[test]
fn concurrent_readers_see_correct_data_under_eviction() {
    let source = Pattern::new(1 << 20, 0);
    let cache = cache(&source, 16, 8);
    let failures = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for thread in 0..6u64 {
            let (cache, failures) = (&cache, &failures);
            scope.spawn(move || {
                for i in 0..400u64 {
                    // Half the threads stream, the others jump about.
                    let offset = if thread % 2 == 0 {
                        i * 700
                    } else {
                        i * 7919 * (thread + 1) % 1_000_000
                    };
                    let mut buf = [0; 900];
                    cache.read_at(offset, &mut buf).unwrap();
                    if !buf.iter().zip(offset..).all(|(b, at)| *b == byte(at)) {
                        failures.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    assert_eq!(failures.into_inner(), 0);
}

#[test]
fn sequential_reads_are_fetched_ahead() {
    let source = Pattern::new(1 << 20, 0);
    let cache = cache(&source, 64, 16);
    for block in 0..6 {
        check(&cache, block * BLOCK as u64, BLOCK);
    }
    wait_until("blocks beyond the reader", || {
        source
            .reads
            .lock()
            .unwrap()
            .iter()
            .any(|(at, len)| at + *len as u64 >= 12 * BLOCK as u64)
    });
    let furthest = source
        .reads
        .lock()
        .unwrap()
        .iter()
        .map(|(at, len)| at + *len as u64)
        .max()
        .unwrap();
    assert!(furthest <= 22 * BLOCK as u64, "read ahead to {furthest}");
}

#[test]
fn scattered_reads_fetch_nothing_extra() {
    let source = Pattern::new(1 << 20, 0);
    let cache = cache(&source, 64, 16);
    for i in 0..20u64 {
        check(&cache, (i * 37 % 100) * 5 * BLOCK as u64, 10);
    }
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(cache.stats().requests, 20);
}

#[test]
fn streaming_leaves_scattered_blocks_cached() {
    let source = Pattern::new(1 << 20, 0);
    let cache = cache(&source, 32, 4);
    for block in [900, 910, 920] {
        check(&cache, block * BLOCK as u64, 10);
    }
    for block in 0..500 {
        check(&cache, block * BLOCK as u64, BLOCK);
    }
    for block in [900, 910, 920] {
        check(&cache, block * BLOCK as u64, 10);
    }
    // Read-ahead may still be running, but only near the stream.
    let scattered = 800 * BLOCK as u64;
    let fetches = source.reads.lock().unwrap().iter().filter(|(at, _)| *at >= scattered).count();
    assert_eq!(fetches, 3, "a scattered block was read again");
}

#[test]
fn a_failed_read_can_be_retried() {
    let source = Pattern::new(1 << 20, 0);
    let cache = cache(&source, 16, 0);
    source.fail.store(true, Ordering::Relaxed);
    assert!(cache.read_at(0, &mut [0; 10]).is_err());
    source.fail.store(false, Ordering::Relaxed);
    check(&cache, 0, 10);
}

#[test]
fn a_source_of_unknown_size_is_refused() {
    let result = CachedSource::new(Pattern::new(0, 0), CacheConfig::default());
    assert!(matches!(result.err(), Some(Error::UnknownSize)));
}
