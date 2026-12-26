//! The session's visible plane: one raster, its dirty region and the debounced refresh.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use bdj_graphics::{DirtyRect, PlaneView, SurfaceSlot};

use crate::awt2d::geom::Rect;
use crate::awt2d::raster::Raster;
use crate::awt2d::region::Region;

use super::pixels::{Content, Pixels};
use super::watch::Watch;

/// How long the plane must be quiet before an unsynced change is presented.
const QUIET: Duration = Duration::from_millis(40);
/// The longest an application that never pauses can hold back a refresh.
const MAX_DELAY: Duration = Duration::from_millis(120);

struct State {
    bounds: Rect,
    dirty: Region,
    open: bool,
    version: u64,
    first_change: Option<Instant>,
    last_change: Option<Instant>,
    refresher: bool,
    stop: bool,
}

impl State {
    fn new(bounds: Rect) -> State {
        State {
            bounds,
            dirty: Region::default(),
            open: false,
            version: 0,
            first_change: None,
            last_change: None,
            refresher: false,
            stop: false,
        }
    }
}

pub struct Plane {
    screen: Arc<Pixels>,
    state: Mutex<State>,
    changed: Condvar,
    surface: Mutex<Option<SurfaceSlot>>,
    // Presents are serialised so versions reach the surface in order.
    presenting: Mutex<()>,
    watch: Watch,
}

impl Plane {
    /// A transparent plane.
    pub fn new(width: i32, height: i32) -> Arc<Plane> {
        Arc::new(Plane {
            screen: Pixels::ready(Raster::new(width, height)),
            state: Mutex::new(State::new(Rect::new(0, 0, width, height))),
            changed: Condvar::new(),
            surface: Mutex::new(None),
            presenting: Mutex::new(()),
            watch: Watch::default(),
        })
    }

    pub fn watch(&self) -> &Watch {
        &self.watch
    }

    /// The raster applications draw into.
    pub fn screen(&self) -> &Arc<Pixels> {
        &self.screen
    }

    pub fn bounds(&self) -> Rect {
        self.lock().bounds
    }

    /// The version of the last presented update.
    pub fn version(&self) -> u64 {
        self.lock().version
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn surface(&self) -> Option<SurfaceSlot> {
        self.surface.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Attach a surface; whatever is already drawn is presented to it.
    pub fn set_surface(self: &Arc<Self>, surface: SurfaceSlot) {
        *self.surface.lock().unwrap_or_else(|e| e.into_inner()) = Some(surface);
        let drawn = {
            let mut st = self.lock();
            st.open = false;
            st.version > 0 || !st.dirty.is_empty()
        };
        if drawn {
            self.touch(self.bounds());
        }
    }

    /// Record a change and make sure it gets presented soon.
    pub fn touch(self: &Arc<Self>, rect: Rect) {
        let rect = rect.intersect(self.bounds());
        if rect.is_empty() {
            return;
        }
        self.watch.painted(rect);
        let now = Instant::now();
        let start = {
            let mut st = self.lock();
            let rect = rect.intersect(st.bounds);
            if rect.is_empty() {
                return;
            }
            st.dirty.add(rect);
            st.last_change = Some(now);
            st.first_change.get_or_insert(now);
            st.stop = false;
            !std::mem::replace(&mut st.refresher, true)
        };
        if start {
            let plane = Arc::downgrade(self);
            std::thread::spawn(move || refresh_loop(&plane));
        } else {
            self.changed.notify_one();
        }
    }

    pub fn present(&self) {
        let Some(surface) = self.surface() else {
            // The changes stay pending for a surface to come; the refresher need not wait.
            self.lock().first_change = None;
            return;
        };
        let deferral = SurfaceCallbackDeferral::new();
        {
            let _order = self.presenting.lock().unwrap_or_else(|e| e.into_inner());
            let (rects, open, version) = {
                let mut st = self.lock();
                st.first_change = None;
                if st.dirty.is_empty() {
                    return;
                }
                (st.dirty.take(), st.open, st.version + 1)
            };
            let content = self.screen.lock();
            let Content::Ready(raster) = &*content else { return };
            if !open && !rects.iter().any(|r| has_ink(raster, *r)) {
                return;
            }
            let dirty: Vec<DirtyRect> = rects
                .iter()
                .map(|r| DirtyRect {
                    x: r.x0 as u32,
                    y: r.y0 as u32,
                    width: r.width() as u32,
                    height: r.height() as u32,
                })
                .collect();
            let view = PlaneView {
                pixels: raster.pixels(),
                width: raster.width as u32,
                height: raster.height as u32,
                version,
            };
            surface.lock().unwrap_or_else(|e| e.into_inner()).present(&view, &dirty);
            let mut st = self.lock();
            st.open = true;
            st.version = version;
        }
        drop(deferral);
        drain_surface_callbacks();
    }

    /// Clear the plane and close the surface.
    pub fn close(&self) {
        self.restart(self.bounds());
    }

    /// Start over with an empty plane of another size; what is drawn next opens the surface
    /// again.
    pub fn resize(&self, width: i32, height: i32) {
        self.restart(Rect::new(0, 0, width, height));
    }

    fn restart(&self, bounds: Rect) {
        let deferral = SurfaceCallbackDeferral::new();
        {
            let _order = self.presenting.lock().unwrap_or_else(|e| e.into_inner());
            if let Content::Ready(r) = &mut *self.screen.lock() {
                if r.bounds() == bounds {
                    r.clear();
                } else {
                    *r = Raster::new(bounds.x1, bounds.y1);
                }
            }
            self.watch.painted(bounds);
            let was_open = {
                let mut st = self.lock();
                st.bounds = bounds;
                st.dirty.clear();
                st.first_change = None;
                st.stop = true;
                std::mem::take(&mut st.open)
            };
            self.changed.notify_all();
            if let (true, Some(s)) = (was_open, self.surface()) {
                s.lock().unwrap_or_else(|e| e.into_inner()).close();
            }
        }
        drop(deferral);
        drain_surface_callbacks();
    }
}

fn has_ink(raster: &Raster, r: Rect) -> bool {
    let w = raster.width as usize;
    raster.pixels()[r.y0 as usize * w..r.y1 as usize * w]
        .chunks_exact(w)
        .any(|row| row[r.x0 as usize..r.x1 as usize].iter().any(|p| *p != 0))
}

/// The refresher ends once the plane has been idle, closed or dropped; the next change
/// starts another.
fn refresh_loop(plane: &Weak<Plane>) {
    const LINGER: Duration = Duration::from_secs(5);
    loop {
        let Some(p) = plane.upgrade() else { return };
        let mut st = p.lock();
        if st.stop {
            st.refresher = false;
            return;
        }
        let Some(first) = st.first_change else {
            let (mut st, timeout) =
                p.changed.wait_timeout(st, LINGER).unwrap_or_else(|e| e.into_inner());
            if timeout.timed_out() && st.first_change.is_none() {
                st.refresher = false;
                return;
            }
            continue;
        };
        let now = Instant::now();
        let last = st.last_change.unwrap_or(first);
        let due = (last + QUIET).min(first + MAX_DELAY);
        if now < due {
            drop(st);
            std::thread::sleep(due - now);
            continue;
        }
        drop(st);
        p.present();
    }
}

thread_local! {
    static CALLBACKS: RefCell<VecDeque<Box<dyn FnOnce()>>> = const { RefCell::new(VecDeque::new()) };
    static DEPTH: Cell<usize> = const { Cell::new(0) };
    static DRAINING: Cell<bool> = const { Cell::new(false) };
}

struct SurfaceCallbackDeferral;

impl SurfaceCallbackDeferral {
    fn new() -> SurfaceCallbackDeferral {
        DEPTH.with(|d| d.set(d.get() + 1));
        SurfaceCallbackDeferral
    }
}

impl Drop for SurfaceCallbackDeferral {
    fn drop(&mut self) {
        DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
        if std::thread::panicking() {
            CALLBACKS.with(|c| c.borrow_mut().clear());
        }
    }
}

/// Run a consumer callback once the plane's locks are released (at once when no present
/// is in progress on this thread).
pub fn defer_surface_callback(callback: Box<dyn FnOnce()>) {
    if DEPTH.with(Cell::get) == 0 {
        callback();
    } else {
        CALLBACKS.with(|c| c.borrow_mut().push_back(callback));
    }
}

fn drain_surface_callbacks() {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            DRAINING.with(|d| d.set(false));
            if std::thread::panicking() {
                CALLBACKS.with(|c| c.borrow_mut().clear());
            }
        }
    }
    if DRAINING.with(Cell::get) || DEPTH.with(Cell::get) != 0 {
        return;
    }
    DRAINING.with(|d| d.set(true));
    let _guard = Guard;
    while let Some(callback) = CALLBACKS.with(|c| c.borrow_mut().pop_front()) {
        callback();
    }
}
