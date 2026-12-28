//! A page of pictures that slides on to the next five, under a row of tabs. The tab of the five
//! that are shown has a colour of its own, whatever is highlighted.

use super::sim::{draw, Canvas, Layout, Shown, Style, BLUE, DRAWN, GOLD, HEIGHT, WHITE, WIDTH};
use super::{Cancelled, Eye, Key, Stage};
use crate::awt2d::geom::Rect;

const CYAN: u32 = 0xFF20_D0F0;
const FRAME: u64 = 40;
/// How long the pictures stay after the highlight has left them.
const LINGERS: u64 = 80;
pub const SCENES: usize = 12;
pub const TABS: usize = 3;
/// How many are shown at once.
pub const EACH: usize = 5;
const STRIP: Rect = Rect { x0: 80, y0: 290, x1: 880, y1: 400 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Bar(usize),
    Tab(usize),
    Scene(usize),
}

pub struct Slides {
    pub now: u64,
    pub at: At,
    pub chosen: Vec<At>,
    /// How often an arrow closed the page.
    pub closed: usize,
    /// The scenes that are shown.
    pub shown: usize,
    takes: u64,
    // From when on, from which scenes, and which way.
    slide: Option<(u64, usize, i32)>,
    bar: Layout,
    pixels: Vec<i32>,
    painted: bool,
    drawn_at: u64,
    has_heads: bool,
}

impl Slides {
    /// `takes` is how long it slides.
    pub fn new(at: At, takes: u64) -> Slides {
        let shown = if let At::Scene(n) = at { n / EACH } else { 0 };
        let mut new = Slides {
            now: 1000,
            at,
            chosen: Vec::new(),
            closed: 0,
            shown,
            takes,
            slide: None,
            bar: Layout::grid(4, 1, (150, 34), (60, 0), Style::Colour),
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
            painted: true,
            drawn_at: 0,
            has_heads: false,
        };
        new.paint();
        new
    }

    /// The same with the head of an arrow at either end of the pictures.
    pub fn with_heads(mut self) -> Slides {
        self.has_heads = true;
        self.paint();
        self
    }

    /// Where the head of an arrow is. It is part of the picture, and no item.
    pub fn head(key: Key) -> Rect {
        Rect::xywh(if key == Key::Left { 64 } else { 884 }, 316, 12, 24)
    }

    pub fn place(&self, item: At) -> Rect {
        match item {
            At::Bar(n) => self.bar.items[n].rect,
            At::Tab(n) => Rect::xywh([92, 150, 220][n], 254, [36, 48, 60][n], 22),
            At::Scene(n) => Rect::xywh(92 + 157 * (n % EACH) as i32, 296, 148, 66),
        }
    }

    /// Open the page anew from the bar and press some keys on it. Pictures may still slide then.
    pub fn open(&mut self, keys: &[Key]) {
        for key in [Key::Popup, Key::Up].iter().chain(keys) {
            self.rest();
            self.key(*key);
        }
        let until = self.now + LINGERS;
        while self.now < until {
            self.painted = false;
            let _ = self.wait(until);
        }
        self.painted = true;
    }

    /// Somebody presses an arrow and lets the pictures come to rest.
    pub fn arrow(&mut self, key: Key) {
        self.key(key);
        self.rest();
    }

    pub fn rest(&mut self) {
        let until = self.now + 2000;
        while self.now < until {
            self.painted = false;
            let _ = self.wait(until);
        }
        self.painted = true;
    }

    fn slid(&self) -> Option<(i32, usize, i32)> {
        let (since, from, way) = self.slide?;
        let part = self.now.saturating_sub(since) as i32 * STRIP.width() / self.takes.max(1) as i32;
        (self.now < since + self.takes).then_some((part, from, way))
    }

    fn paint(&mut self) {
        let slid = self.slid();
        let mut canvas = Canvas { pixels: &mut self.pixels };
        canvas.fill(Rect::new(0, 0, WIDTH, HEIGHT), 0);
        let selected = if let At::Bar(n) = self.at { Some(n) } else { None };
        draw(&self.bar, &Shown { selected, top: 0, drawn: DRAWN }, self.now, &mut canvas);
        if selected.is_none() {
            canvas.text(self.bar.label(self.bar.items[2].rect), 2, CYAN);
            canvas.fill(Rect::new(60, 240, 900, 420), BLUE);
            match slid {
                Some((by, from, way)) => {
                    scenes(&mut canvas, from, -way * by, None);
                    scenes(&mut canvas, self.shown, way * (STRIP.width() - by), None);
                }
                None => scenes(&mut canvas, self.shown, 0, if let At::Scene(n) = self.at { Some(n) } else { None }),
            }
            for key in [Key::Left, Key::Right].into_iter().filter(|_| self.has_heads) {
                let head = Slides::head(key);
                for y in head.y0..head.y1 {
                    let wide = (y - head.y0).min(head.y1 - 1 - y) + 1;
                    let x = if key == Key::Left { head.x1 - wide } else { head.x0 };
                    Canvas { pixels: &mut self.pixels }.fill(Rect::xywh(x, y, wide, 1), WHITE);
                }
            }
            for n in 0..TABS {
                let is_current = n == slid.map_or(self.shown, |(_, from, _)| from);
                let colour = if self.at == At::Tab(n) { GOLD } else if is_current { CYAN } else { WHITE };
                let r = [Rect::xywh(92, 258, 36, 14), Rect::xywh(150, 258, 48, 14), Rect::xywh(220, 258, 60, 14)][n];
                Canvas { pixels: &mut self.pixels }.text(r, 300 + n, colour);
            }
        }
        self.drawn_at = self.now;
        self.painted = true;
    }

    fn show_scenes(&mut self, to: usize, way: i32) {
        if to != self.shown {
            self.slide = Some((self.now + LINGERS, self.shown, way));
            self.shown = to;
        }
    }

    fn key(&mut self, key: Key) {
        if key == Key::Enter {
            self.chosen.push(self.at);
        }
        self.closed += usize::from(key == Key::Down && matches!(self.at, At::Scene(_)));
        match (self.at, key) {
            (At::Bar(2), Key::Enter | Key::Up) => (self.at, self.shown) = (At::Scene(0), 0),
            (At::Bar(n), Key::Left | Key::Right) => self.at = At::Bar((n + if key == Key::Left { 3 } else { 1 }) % 4),
            (At::Tab(_), Key::Popup) | (At::Scene(_), Key::Popup | Key::Down) => self.at = At::Bar(2),
            (At::Tab(n), Key::Enter) => self.show_scenes(n, if n > self.shown { 1 } else { -1 }),
            (At::Tab(n), Key::Left) => self.at = At::Tab(n.saturating_sub(1)),
            (At::Tab(n), Key::Right) => self.at = At::Tab((n + 1).min(TABS - 1)),
            (At::Tab(_), Key::Down) => self.at = At::Scene(self.shown * EACH),
            (At::Scene(_), Key::Up) => self.at = At::Tab(self.shown),
            (At::Scene(n), Key::Left | Key::Right) => {
                let to = (n + if key == Key::Left { SCENES - 1 } else { 1 }) % SCENES;
                self.at = At::Scene(to);
                self.show_scenes(to / EACH, if key == Key::Left { -1 } else { 1 });
            }
            _ => return,
        }
        self.paint();
    }
}

fn scenes(canvas: &mut Canvas, page: usize, by: i32, lit: Option<usize>) {
    for n in page * EACH..((page + 1) * EACH).min(SCENES) {
        let x = 92 + 157 * (n % EACH) as i32 + by;
        let (frame, text) = if lit == Some(n) { (GOLD, GOLD) } else { (WHITE, WHITE) };
        let clip = |r: Rect| r.intersect(STRIP);
        canvas.fill(clip(Rect::xywh(x, 296, 148, 66)), frame);
        let mut seed = n as u32 * 7919 + 17;
        for _ in 0..40 {
            seed = seed.wrapping_mul(0x9E37_79B1).rotate_left(11);
            let (dx, dy, w, h) = (seed % 120, seed >> 8 & 31, 8 + (seed >> 16 & 31), 8 + (seed >> 24 & 31));
            let part = Rect::xywh(x + 3 + dx as i32, 299 + dy as i32, w as i32, h as i32);
            canvas.fill(clip(part.intersect(Rect::xywh(x + 3, 299, 142, 60))), 0xFF00_0000 | seed.wrapping_mul(0x9E37_79B1) >> 8);
        }
        let label = Rect::xywh(x + 60, 374, 28, 16);
        if STRIP.contains(label) {
            canvas.text(label, 400 + n, text);
        }
    }
}

impl Stage for Slides {
    fn now(&self) -> u64 {
        self.now
    }

    fn wait(&mut self, until: u64) -> Result<(), Cancelled> {
        if self.painted {
            return Ok(());
        }
        let next = self.drawn_at + FRAME;
        if self.slide.is_none() || next > until {
            self.now = until.max(self.now + 1);
            return Ok(());
        }
        self.now = next.max(self.now);
        if self.slid().is_none() {
            self.slide = None;
        }
        self.paint();
        Ok(())
    }

    fn show(&mut self, eye: &mut Eye) {
        if std::mem::take(&mut self.painted) {
            eye.look(&self.pixels, &[Rect::new(0, 0, WIDTH, HEIGHT)], self.now);
        }
    }

    fn press(
        &mut self,
        key: Key,
        eye: &mut Eye,
        expected: &mut dyn FnMut(&Eye) -> bool,
    ) -> Result<bool, Cancelled> {
        self.show(eye);
        if !expected(eye) {
            return Ok(false);
        }
        self.now += 1;
        self.key(key);
        Ok(true)
    }
}
