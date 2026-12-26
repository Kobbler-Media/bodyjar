//! What a BD-J title shows on the overlay: its graphics, with its background
//! below them wherever there is no film.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use bdj_graphics::{PlaneObserver, PlaneReadout, PlaneUpdate, PlaneView, UpdateKind};
use bdj_platform::awt2d::raster::Raster;

use super::film::{compose, scaled, Film};
use crate::overlay::{Frame, OverlaySlot, Plane, Rect};

#[derive(Clone)]
struct Planes {
    graphics: PlaneReadout,
    background: PlaneReadout,
}

/// The graphics over the background, kept only while the background shows.
struct Mix {
    background: Raster,
    pixels: Raster,
}

#[derive(Default)]
struct State {
    planes: Option<Planes>,
    /// The film the overlay was last composed for.
    film: Film,
    mix: Option<Mix>,
    painter: Option<JoinHandle<()>>,
}

/// The film as the player has it, for the painter to follow.
#[derive(Default)]
struct Wanted {
    film: Film,
    changed: bool,
    stop: bool,
}

struct Shared {
    /// Locked while composing.
    state: Mutex<State>,
    /// Only ever locked for a moment.
    wanted: Mutex<Wanted>,
    news: Condvar,
    /// Whether anything can be seen on either plane.
    drawn: AtomicBool,
    background: AtomicBool,
    overlay: OverlaySlot,
}

#[derive(Clone)]
pub(crate) struct JavaPlanes(Arc<Shared>);

impl JavaPlanes {
    pub fn new(overlay: OverlaySlot) -> Self {
        Self(Arc::new(Shared {
            state: Mutex::default(),
            wanted: Mutex::default(),
            news: Condvar::new(),
            drawn: AtomicBool::new(false),
            background: AtomicBool::new(false),
            overlay,
        }))
    }

    pub(super) fn attach(&self, graphics: &PlaneReadout, background: &PlaneReadout) -> std::io::Result<()> {
        let painter = {
            let planes = self.clone();
            std::thread::Builder::new().name("bodyjar-overlay".into()).spawn(move || planes.paint())?
        };
        self.lock().painter = Some(painter);
        self.watch(graphics, background);
        Ok(())
    }

    fn watch(&self, graphics: &PlaneReadout, background: &PlaneReadout) {
        self.lock().planes = Some(Planes { graphics: graphics.clone(), background: background.clone() });
        graphics.set_observer(Some(Arc::new(GraphicsChanged(self.clone()))));
        background.set_observer(Some(Arc::new(BackgroundChanged(self.clone()))));
    }

    pub(super) fn detach(&self) {
        let painter = {
            let mut state = self.lock();
            // The observers lead back here.
            if let Some(planes) = state.planes.take() {
                planes.graphics.set_observer(None);
                planes.background.set_observer(None);
            }
            state.painter.take()
        };
        self.wanted().stop = true;
        self.0.news.notify_all();
        if let Some(painter) = painter {
            let _ = painter.join();
        }
    }

    /// Whether the title has a menu up: graphics, or a background with no film to see.
    pub fn is_visible(&self) -> bool {
        let background = self.0.background.load(Ordering::Relaxed);
        self.0.drawn.load(Ordering::Relaxed) || background && self.wanted().film == Film::Gone
    }

    /// Returns at once: composing the whole overlay takes too long for a thread that reads.
    pub fn set_film(&self, film: Film) {
        let mut wanted = self.wanted();
        wanted.film = film;
        wanted.changed = true;
        self.0.news.notify_all();
    }

    fn paint(&self) {
        loop {
            let film = {
                let idle = |wanted: &mut Wanted| !wanted.changed && !wanted.stop;
                let wanted = self.0.news.wait_while(self.wanted(), idle);
                let mut wanted = wanted.unwrap_or_else(PoisonError::into_inner);
                if wanted.stop {
                    return;
                }
                wanted.changed = false;
                wanted.film
            };
            self.follow(film);
        }
    }

    fn follow(&self, film: Film) {
        let mut state = self.lock();
        state.film = film;
        if self.0.background.load(Ordering::Relaxed) {
            self.show(&mut state, None);
        }
    }

    /// Sends the whole overlay again.
    pub(super) fn repaint(&self) {
        self.show(&mut self.lock(), None);
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wanted(&self) -> MutexGuard<'_, Wanted> {
        self.0.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands changed parts, or everything, to the host.
    fn show(&self, state: &mut State, dirty: Option<&[Rect]>) {
        let Some(planes) = state.planes.clone() else { return };
        let sent = planes.graphics.with_presented(|view| self.send(state, &planes, Some(view), dirty));
        if sent.is_none() {
            self.send(state, &planes, None, dirty);
        }
    }

    fn send(&self, state: &mut State, planes: &Planes, graphics: Option<&PlaneView<'_>>, dirty: Option<&[Rect]>) {
        let overlay = &self.0.overlay;
        let size = |view: &PlaneView<'_>| (view.width, view.height);
        let shown = graphics.map(size).or_else(|| planes.background.with_presented(size));
        let Some((width, height)) = shown else {
            state.mix = None;
            return overlay.clear(Plane::Java);
        };
        let whole = [Rect::new(0, 0, width, height)];
        let film = state.film.on_plane(width, height);
        if !self.0.background.load(Ordering::Relaxed) || film == whole[0] {
            let dirty = if state.mix.take().is_some() { None } else { dirty };
            return match graphics {
                Some(view) => overlay.frame(&frame(width, height, view.pixels, dirty.unwrap_or(&whole))),
                None => overlay.clear(Plane::Java),
            };
        }

        let fits = |mix: &Mix| (mix.pixels.width as u32, mix.pixels.height as u32) == (width, height);
        let dirty = if state.mix.as_ref().is_some_and(fits) { dirty.unwrap_or(&whole) } else { &whole };
        let mix = match &mut state.mix {
            Some(mix) if fits(mix) => mix,
            stale => {
                let copy = planes.background.with_presented(|view| {
                    Raster::from_pixels(view.width as i32, view.height as i32, Arc::new(view.pixels.to_vec()))
                });
                // It closed just now; that is told next.
                let Some(copy) = copy else { return };
                stale.insert(Mix {
                    background: scaled(copy, width, height),
                    pixels: Raster::new(width as i32, height as i32),
                })
            }
        };
        for area in dirty {
            compose(&mut mix.pixels, *area, graphics.map(|view| view.pixels), &mix.background, film);
        }
        overlay.frame(&frame(width, height, mix.pixels.pixels(), dirty));
    }
}

struct GraphicsChanged(JavaPlanes);

impl PlaneObserver for GraphicsChanged {
    fn plane_update(&self, update: &PlaneUpdate<'_>) {
        let mut state = self.0.lock();
        let dirty: Vec<Rect> = update.dirty.iter().map(|r| Rect::new(r.x, r.y, r.width, r.height)).collect();
        // Titles hide their menus by clearing them, and leave the plane open. Look at the
        // whole plane only when what was drawn may have been the last of it.
        let was = self.0.0.drawn.load(Ordering::Relaxed);
        let drawn = update.with_pixels(|pixels| {
            dirty.iter().any(|r| {
                let mut rows = pixels.chunks_exact(update.width as usize).skip(r.y as usize).take(r.h as usize);
                rows.any(|row| has_ink(&row[r.x as usize..(r.x + r.w) as usize]))
            }) || was && has_ink(pixels)
        });
        self.0.0.drawn.store(drawn.unwrap_or(false), Ordering::Relaxed);
        let changed = (update.kind == UpdateKind::Dirty).then_some(&dirty[..]);
        self.0.show(&mut state, changed);
    }
}

struct BackgroundChanged(JavaPlanes);

impl PlaneObserver for BackgroundChanged {
    fn plane_update(&self, update: &PlaneUpdate<'_>) {
        let mut state = self.0.lock();
        let inked = update.with_pixels(has_ink).unwrap_or(false);
        let was = self.0.0.background.swap(inked, Ordering::Relaxed);
        if (was || inked) && state.film != Film::Whole {
            if inked {
                state.mix = None;
            }
            self.0.show(&mut state, None);
        }
    }
}

fn has_ink(pixels: &[i32]) -> bool {
    pixels.iter().any(|&argb| argb as u32 >> 24 != 0)
}

fn frame<'a>(width: u32, height: u32, pixels: &'a [i32], dirty: &'a [Rect]) -> Frame<'a> {
    Frame { plane: Plane::Java, width, height, pixels: bytemuck::cast_slice(pixels), dirty, pts: None }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use bdj_graphics::{DirtyRect, PlaneCompositor, PlaneHandles};

    use super::*;
    use crate::overlay::OverlayBuffer;

    const RED: i32 = 0xffff_0000_u32 as i32;
    const BLUE: i32 = 0xff00_00ff_u32 as i32;
    const HALF_WHITE: i32 = 0x80ff_ffff_u32 as i32;
    /// Half white over red.
    const PINK: i32 = 0xffff_8080_u32 as i32;
    const RIGHT_HALF: [f32; 4] = [0.5, 0.0, 0.5, 1.0];

    struct Title {
        planes: JavaPlanes,
        graphics: PlaneHandles,
        background: PlaneHandles,
        host: OverlayBuffer,
    }

    impl Title {
        fn new() -> Self {
            let host = OverlayBuffer::default();
            let overlay = OverlaySlot::default();
            overlay.set(Some(Box::new(host.clone())));
            let planes = JavaPlanes::new(overlay);
            let (graphics, background) = (PlaneCompositor::build(), PlaneCompositor::build());
            planes.watch(&graphics.readout, &background.readout);
            Self { planes, graphics, background, host }
        }

        fn draw(plane: &PlaneHandles, width: u32, pixels: &[i32], dirty: DirtyRect) {
            let view = PlaneView { pixels, width, height: pixels.len() as u32 / width, version: 1 };
            plane.slot.lock().unwrap().present(&view, &[dirty]);
        }

        fn paint(&self, pixels: [i32; 4]) {
            Self::draw(&self.graphics, 4, &pixels, DirtyRect::full(4, 1));
        }

        fn show_behind(&self, pixels: &[i32]) {
            let width = pixels.len() as u32;
            Self::draw(&self.background, width, pixels, DirtyRect::full(width, 1));
        }

        /// Composes for a film right away, without the painter.
        fn film(&self, film: Film) {
            self.planes.set_film(film);
            self.planes.follow(film);
        }

        /// The row on screen, and what changed since the last look.
        fn screen(&self) -> (Vec<i32>, Vec<(u32, u32)>) {
            self.host.with(Plane::Java, |image| {
                let changed = std::mem::take(&mut image.dirty).iter().map(|r| (r.x, r.w)).collect();
                (image.pixels.iter().map(|&p| p as i32).collect(), changed)
            })
        }

        fn row(&self) -> Vec<i32> {
            self.screen().0
        }
    }

    #[test]
    fn the_background_fills_what_the_film_leaves_free() {
        let title = Title::new();
        title.show_behind(&[RED; 4]);
        title.paint([HALF_WHITE, 0, HALF_WHITE, 0]);
        assert_eq!(title.row(), [HALF_WHITE, 0, HALF_WHITE, 0], "behind a whole film");
        title.film(Film::Window(RIGHT_HALF.into()));
        assert_eq!(title.row(), [PINK, RED, HALF_WHITE, 0], "around a small one");
        title.film(Film::Gone);
        assert_eq!(title.row(), [PINK, RED, PINK, RED], "without one");
        title.film(Film::Whole);
        assert_eq!(title.screen(), (vec![HALF_WHITE, 0, HALF_WHITE, 0], vec![(0, 4)]));
        assert!(title.planes.lock().mix.is_none(), "kept for nothing");
    }

    #[test]
    fn only_what_was_drawn_is_composed_again() {
        let title = Title::new();
        title.show_behind(&[RED; 4]);
        title.film(Film::Gone);
        title.paint([0; 4]);
        title.screen();
        Title::draw(&title.graphics, 4, &[0, BLUE, 0, 0], DirtyRect { x: 1, y: 0, width: 1, height: 1 });
        assert_eq!(title.screen(), (vec![RED, BLUE, RED, RED], vec![(1, 1)]));
    }

    #[test]
    fn a_background_shows_without_graphics_and_leaves_with_its_title() {
        let title = Title::new();
        title.film(Film::Gone);
        title.show_behind(&[RED, BLUE]);
        assert_eq!(title.row(), [RED, BLUE]);
        title.paint([0, 0, 0, HALF_WHITE]);
        assert_eq!(title.row()[0], RED, "scaled up to the graphics");
        assert_eq!(title.row().len(), 4);
        title.graphics.slot.lock().unwrap().close();
        assert_eq!(title.row(), [RED, BLUE], "the graphics closed");
        title.background.slot.lock().unwrap().close();
        assert_eq!(title.row(), [0, 0]);
        assert!(!title.host.with(Plane::Java, |image| image.visible));
    }

    #[test]
    fn a_new_background_replaces_the_old_one() {
        let title = Title::new();
        title.film(Film::Gone);
        title.paint([0, 0, 0, BLUE]);
        for (behind, row) in [([RED; 4], [RED, RED, RED, BLUE]), ([BLUE; 4], [BLUE; 4]), ([0; 4], [0, 0, 0, BLUE])] {
            title.show_behind(&behind);
            assert_eq!(title.row(), row);
        }
    }

    #[test]
    fn a_background_alone_is_a_menu_only_without_a_film() {
        let title = Title::new();
        title.show_behind(&[RED; 4]);
        for (film, visible) in [(Film::Whole, false), (Film::Window(RIGHT_HALF.into()), false), (Film::Gone, true)] {
            title.film(film);
            assert_eq!(title.planes.is_visible(), visible, "{film:?}");
        }
        title.film(Film::Whole);
        title.paint([0, 0, 0, BLUE]);
        assert!(title.planes.is_visible());
        title.paint([0; 4]);
        assert!(!title.planes.is_visible());
    }

    #[test]
    fn a_change_of_film_does_not_wait_for_the_overlay() {
        let title = Title::new();
        title.planes.attach(&title.graphics.readout, &title.background.readout).unwrap();
        title.show_behind(&[RED; 4]);
        title.host.with(Plane::Java, |_| {
            // The painter gets stuck at the host with the first of these.
            for film in [Film::Gone, Film::Whole, Film::Gone] {
                title.planes.set_film(film);
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(title.planes.is_visible());
        });
        let end = Instant::now() + Duration::from_secs(5);
        while title.row() != [RED; 4] {
            assert!(Instant::now() < end, "never painted");
            std::thread::sleep(Duration::from_millis(1));
        }
        title.planes.detach();
        assert!(title.planes.lock().painter.is_none());
    }
}
