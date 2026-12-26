//! Full-screen pixel buffers are used again rather than freed: titles draw on threads of
//! their own, and allocators keep what each such thread freed resident.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Pixels below which a buffer is left to the allocator.
const LARGE: usize = 1 << 18;
/// Pixels kept at most: two full HD planes.
const KEPT: usize = 2 * 1920 * 1080;

static POOL: Mutex<Pool> = Mutex::new(Pool { idle: Vec::new() });
static ALLOCATED: AtomicU64 = AtomicU64::new(0);

/// Transparent pixels.
pub fn take(len: usize) -> Vec<i32> {
    if len < LARGE {
        return vec![0; len];
    }
    let idle = pool().take(len);
    if let Some(mut pixels) = idle {
        pixels.clear();
        pixels.resize(len, 0);
        return pixels;
    }
    ALLOCATED.fetch_add(1, Ordering::Relaxed);
    vec![0; len]
}

/// Hand back a buffer nobody uses any more.
pub fn give(pixels: Vec<i32>) {
    if (LARGE..=KEPT).contains(&pixels.capacity()) {
        let evicted = pool().give(pixels);
        drop(evicted);
    }
}

/// How many large buffers had to be allocated so far.
pub fn allocated() -> u64 {
    ALLOCATED.load(Ordering::Relaxed)
}

fn pool() -> MutexGuard<'static, Pool> {
    POOL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Idle buffers, oldest first.
struct Pool {
    idle: Vec<Vec<i32>>,
}

impl Pool {
    /// The tightest fit, unless it would waste more than it holds.
    fn take(&mut self, len: usize) -> Option<Vec<i32>> {
        let fits = |b: &Vec<i32>| (len..=2 * len).contains(&b.capacity());
        let best = (0..self.idle.len())
            .filter(|i| fits(&self.idle[*i]))
            .min_by_key(|i| self.idle[*i].capacity())?;
        Some(self.idle.remove(best))
    }

    /// What no longer fits comes back, to be freed outside the lock.
    fn give(&mut self, pixels: Vec<i32>) -> Vec<Vec<i32>> {
        self.idle.push(pixels);
        let mut total: usize = self.idle.iter().map(Vec::capacity).sum();
        let mut surplus = 0;
        while total > KEPT {
            total -= self.idle[surplus].capacity();
            surplus += 1;
        }
        self.idle.drain(..surplus).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: usize = KEPT / 2;

    fn pool_of(sizes: &[usize]) -> Pool {
        Pool { idle: sizes.iter().map(|n| Vec::with_capacity(*n)).collect() }
    }

    #[test]
    fn the_tightest_fit_is_used_again() {
        for (idle, len, expected) in [
            (&[HD][..], HD, Some(HD)),
            (&[HD, HD / 2], HD / 2, Some(HD / 2)),
            (&[HD / 2], HD, None),
            (&[HD], HD / 2 - 1, None),
            (&[], HD, None),
        ] {
            let got = pool_of(idle).take(len).map(|b| b.capacity());
            assert_eq!(got, expected, "{len} from {idle:?}");
        }
    }

    #[test]
    fn the_oldest_make_room() {
        let mut pool = pool_of(&[HD / 2, HD]);
        let freed: Vec<_> = pool.give(Vec::with_capacity(HD)).iter().map(Vec::capacity).collect();
        assert_eq!(freed, [HD / 2]);
        assert_eq!(pool.idle.len(), 2);
    }

    #[test]
    fn a_used_buffer_comes_back_transparent() {
        give(vec![7; LARGE]);
        assert!(take(LARGE).iter().all(|p| *p == 0));
    }
}
