//! News for a watcher of the plane: what was painted, and which keys the menu got.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Instant;

use crate::awt2d::geom::Rect;
use crate::awt2d::region::Region;

#[derive(Default)]
struct News {
    // None while nobody watches.
    painted: Option<Region>,
    keys: u64,
    calls: u64,
}

/// Collects the news for one watcher.
#[derive(Default)]
pub struct Watch {
    news: Mutex<News>,
    arrived: Condvar,
}

impl Watch {
    fn lock(&self) -> MutexGuard<'_, News> {
        self.news.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn painted(&self, area: Rect) {
        if let Some(region) = &mut self.lock().painted {
            region.add(area);
            self.arrived.notify_all();
        }
    }

    pub fn key(&self) {
        self.lock().keys += 1;
        self.arrived.notify_all();
    }

    pub fn keys(&self) -> u64 {
        self.lock().keys
    }

    /// End the current wait early.
    pub fn call(&self) {
        self.lock().calls += 1;
        self.arrived.notify_all();
    }

    /// Start watching; everything in `area` counts as painted.
    pub fn start(&self, area: Rect) {
        self.lock().painted.get_or_insert_default().add(area);
    }

    /// The areas painted since the last time.
    pub fn take(&self) -> Vec<Rect> {
        self.lock().painted.as_mut().map(Region::take).unwrap_or_default()
    }

    /// Whether something was painted since the last time.
    pub fn has_news(&self) -> bool {
        self.lock().painted.as_ref().is_some_and(|p| !p.is_empty())
    }

    /// Wait for paint, a key, a call or a moment.
    pub fn wait(&self, until: Instant) {
        let mut news = self.lock();
        let (keys, calls) = (news.keys, news.calls);
        while news.painted.as_ref().is_none_or(Region::is_empty) && (keys, calls) == (news.keys, news.calls) {
            let Some(left) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else { return };
            news = self.arrived.wait_timeout(news, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}
