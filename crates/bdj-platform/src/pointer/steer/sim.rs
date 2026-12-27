//! A menu that exists only as numbers, on a clock of its own.

use crate::awt2d::geom::Rect;

use super::{Cancelled, Eye, Key, Stage};

pub const WIDTH: i32 = 960;
pub const HEIGHT: i32 = 540;

pub const WHITE: u32 = 0xFFF0_F0F0;
pub const GOLD: u32 = 0xFFF0_C020;
pub const BLUE: u32 = 0xFF30_48A0;
/// So bright that white text on it hardly shows.
const PALE: u32 = 0xFFE8_E0C8;
const PANEL: u32 = 0xFF10_1840;

/// Where the first item is explained.
pub const EXPLANATION: Rect = Rect { x0: 40, y0: 10, x1: 900, y1: 86 };

/// How the highlighted item stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Text in another colour.
    Colour,
    /// A bar behind the text.
    Bar,
    /// A pale bar behind text that stays white.
    Pale,
    /// The same, darker towards the bottom.
    Shaded,
    Frame,
    /// An arrow to the left of the item.
    Marker,
    /// The item gets bigger and brighter.
    Grow,
    /// The bar keeps changing its brightness.
    Pulse,
    /// A bar that lets the film through, which is all there is: the items are part of the film.
    Film,
}

/// What moves without anyone pressing a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Still,
    /// A clock in the corner, ticking three times a second.
    Clock,
    /// Something flying across the whole menu.
    Comet,
    /// A strip of changing patterns above the items.
    Loop,
}

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub rect: Rect,
    pub row: i32,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub items: Vec<Item>,
    pub wraps: bool,
    pub style: Style,
    pub motion: Motion,
    /// From key to paint, in milliseconds.
    pub latency: u64,
    /// The pause between taking the old highlight away and drawing the new one.
    pub gap: u64,
    /// The longest pause a busy machine makes before and within a repaint.
    pub stalls: u64,
    /// Whether a text elsewhere describes the item.
    pub describes: bool,
    /// Whether a panel above the items explains the first one, and only that.
    pub explains: bool,
    /// How much of the item's width its label takes, in percent.
    pub label: i32,
    /// Whether the background is a faint texture instead of transparent.
    pub textured: bool,
    /// How many of the items (one column then) are visible at once.
    pub window: Option<usize>,
    /// Whether the highlight of a scrolling list stays in place.
    pub fixed: bool,
}

impl Layout {
    pub fn new(items: Vec<Item>, style: Style) -> Layout {
        Layout {
            items,
            wraps: false,
            style,
            motion: Motion::Still,
            latency: 5,
            gap: 0,
            stalls: 0,
            describes: false,
            explains: false,
            label: 100,
            textured: false,
            window: None,
            fixed: false,
        }
    }

    pub fn grid(cols: i32, rows: i32, (w, h): (i32, i32), (gx, gy): (i32, i32), style: Style) -> Layout {
        let (x0, y0) = (60, HEIGHT - 40 - rows * (h + gy));
        let items = (0..rows)
            .flat_map(|r| (0..cols).map(move |c| (r, c)))
            .map(|(row, c)| Item {
                rect: Rect::xywh(x0 + c * (w + gx), y0 + row * (h + gy), w - (c * 7 + row * 11) % 24, h),
                row,
                enabled: true,
            })
            .collect();
        Layout::new(items, style)
    }

    /// The text of an item.
    pub fn label(&self, r: Rect) -> Rect {
        Rect::new(r.x0 + 8, r.y0 + 5, r.x0 + 8 + (r.width() - 16) * self.label / 100, r.y1 - 5)
    }

    pub fn step(&self, at: usize, key: Key) -> usize {
        let from = self.items[at];
        let (kx, ky) = key.direction();
        let enabled = |i: &usize| self.items[*i].enabled && *i != at;
        if kx != 0 {
            let row: Vec<usize> =
                (0..self.items.len()).filter(|i| self.items[*i].row == from.row).filter(enabled).collect();
            let ahead = |i: &usize| (*i > at) == (kx > 0);
            let next = |pick: &mut dyn Iterator<Item = usize>| if kx > 0 { pick.next() } else { pick.last() };
            let found = next(&mut row.iter().copied().filter(ahead));
            let around = || if self.wraps { next(&mut row.iter().copied().filter(|i| !ahead(i))) } else { None };
            return found.or_else(around).unwrap_or(at);
        }
        let rows = self.items.iter().map(|i| i.row).max().unwrap_or(0) + 1;
        let mut row = from.row;
        for _ in 0..rows {
            row += ky;
            if self.wraps {
                row = row.rem_euclid(rows);
            }
            let near = (0..self.items.len())
                .filter(enabled)
                .filter(|i| self.items[*i].row == row)
                .min_by_key(|i| (self.items[*i].rect.x0 - from.rect.x0).abs());
            if let Some(i) = near {
                return i;
            }
        }
        at
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub selected: Option<usize>,
    pub top: usize,
    /// How many items a repaint has got to; the rest is still blank.
    pub drawn: usize,
}

/// All of them.
pub const DRAWN: usize = usize::MAX;

pub struct Sim {
    pub layout: Layout,
    pub now: u64,
    pub selected: usize,
    top: usize,
    shown: Shown,
    due: Vec<(u64, Shown)>,
    pixels: Vec<i32>,
    painted: bool,
    drawn_at: u64,
    pub activated: Vec<usize>,
    pub keys: usize,
    pub cancel_at: Option<u64>,
    pub late_at: Option<u64>,
    seed: u32,
}

impl Sim {
    pub fn new(layout: Layout, selected: usize) -> Sim {
        let shown = Shown { selected: Some(selected), top: 0, drawn: DRAWN };
        let mut sim = Sim {
            layout,
            now: 1000,
            selected,
            top: 0,
            shown,
            due: Vec::new(),
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
            painted: true,
            drawn_at: 0,
            activated: Vec::new(),
            keys: 0,
            cancel_at: None,
            late_at: None,
            seed: 1,
        };
        sim.paint();
        sim
    }

    pub fn place(&self, item: usize) -> Option<Rect> {
        place(&self.layout, &self.shown, item)
    }

    pub fn item_near(&self, (x, y): (i32, i32), reach: i32) -> Vec<usize> {
        let near = |r: Rect| {
            Rect::new(r.x0 - reach, r.y0 - reach, r.x1 + reach, r.y1 + reach).contains(Rect::xywh(x, y, 1, 1))
        };
        (0..self.layout.items.len()).filter(|i| self.place(*i).is_some_and(near)).collect()
    }

    /// Press a key and stop where the menu has cleared its items and not yet drawn them again.
    pub fn interrupt(&mut self, key: Key) {
        self.key(key);
        while self.shown.drawn > 0 {
            let _ = self.wait(u64::MAX);
        }
    }

    /// Let the menu finish what it is doing.
    pub fn rest(&mut self) {
        let until = self.due.last().map_or(0, |d| d.0).max(self.now) + 1000;
        while self.now < until {
            let _ = self.wait(until);
        }
    }

    fn stall(&mut self) -> u64 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        // Mostly short, now and then long.
        let share = u64::from(self.seed >> 16 & 0xFF);
        self.layout.stalls * share * share / (255 * 255)
    }

    fn frame(&self) -> Option<u64> {
        match self.layout.motion {
            _ if self.layout.style == Style::Pulse => Some(40),
            Motion::Still => None,
            Motion::Clock => Some(330),
            Motion::Comet | Motion::Loop => Some(40),
        }
    }

    fn paint(&mut self) {
        let mut canvas = Canvas { pixels: &mut self.pixels };
        canvas.pixels.fill(0);
        draw(&self.layout, &self.shown, self.now, &mut canvas);
        self.drawn_at = self.now;
        self.painted = true;
    }

    fn key(&mut self, key: Key) {
        if key == Key::Enter {
            self.activated.push(self.selected);
            return;
        }
        let to = self.layout.step(self.selected, key);
        if to == self.selected {
            return;
        }
        self.selected = to;
        if let Some(window) = self.layout.window {
            let last = self.layout.items.len() - window;
            self.top = if self.layout.fixed {
                to.saturating_sub(1).min(last)
            } else {
                self.top.clamp((to + 1).saturating_sub(window), to)
            };
        }
        let shown = Shown { selected: Some(to), top: self.top, drawn: DRAWN };
        // Repaints follow one another, however late the one before is.
        let mut at = self.due.last().map_or(0, |d| d.0).max(self.now) + self.layout.latency;
        if self.layout.gap > 0 {
            self.due.push((at, Shown { selected: None, ..shown }));
        }
        at += self.layout.gap;
        if self.layout.stalls > 0 {
            for drawn in [0, self.layout.items.len() / 2] {
                at += self.stall();
                self.due.push((at, Shown { drawn, ..shown }));
            }
            at += self.stall();
        }
        self.due.push((at, shown));
    }
}

impl Stage for Sim {
    fn now(&self) -> u64 {
        self.now
    }

    fn is_late(&self) -> bool {
        self.late_at.is_some_and(|t| self.now >= t)
    }

    fn wait(&mut self, until: u64) -> Result<(), Cancelled> {
        if self.cancel_at.is_some_and(|t| self.now >= t) {
            return Err(Cancelled);
        }
        let due = self.due.first().map_or(u64::MAX, |d| d.0);
        let frame = self.frame().map_or(u64::MAX, |f| self.drawn_at + f);
        let next = due.min(frame);
        if next > until {
            self.now = until.max(self.now + 1);
            return Ok(());
        }
        self.now = next.max(self.now);
        if due <= self.now {
            self.shown = self.due.remove(0).1;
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
        self.keys += 1;
        self.now += 1;
        self.key(key);
        Ok(true)
    }
}

fn place(layout: &Layout, shown: &Shown, item: usize) -> Option<Rect> {
    let rect = layout.items[item].rect;
    let Some(window) = layout.window else { return Some(rect) };
    let slot = item.checked_sub(shown.top).filter(|s| *s < window)?;
    let slot = layout.items[slot].rect;
    Some(Rect::xywh(slot.x0, slot.y0, rect.width(), rect.height()))
}

pub struct Canvas<'a> {
    pub pixels: &'a mut [i32],
}

impl Canvas<'_> {
    pub fn fill(&mut self, r: Rect, argb: u32) {
        let r = r.intersect(Rect::new(0, 0, WIDTH, HEIGHT));
        for y in r.y0..r.y1 {
            let at = (y * WIDTH) as usize;
            self.pixels[at + r.x0 as usize..at + r.x1 as usize].fill(argb as i32);
        }
    }

    /// Strokes that differ from label to label.
    pub fn text(&mut self, r: Rect, label: usize, argb: u32) {
        let mut seed = label as u32 * 7919 + 17;
        let mut x = r.x0;
        while x + 4 <= r.x1 {
            seed = seed.wrapping_mul(0x9E37_79B1).rotate_left(11);
            let top = (seed % (r.height() as u32 / 2)) as i32;
            self.fill(Rect::new(x, r.y0 + if seed & 64 == 0 { top } else { 0 }, x + 4, r.y1 - if seed & 64 == 0 { 0 } else { top }), argb);
            x += 7;
        }
    }
}

pub fn draw(layout: &Layout, shown: &Shown, now: u64, c: &mut Canvas) {
    if layout.textured {
        for (i, p) in c.pixels.iter_mut().enumerate() {
            let v = (i as u32).wrapping_mul(0x9E37_79B1) >> 29;
            *p = (0xFF60_2010 + v * 0x0002_0202) as i32;
        }
    }
    let shift = |t: u32| (now / u64::from(t)) as i32;
    match layout.motion {
        Motion::Still => {}
        Motion::Clock => c.text(Rect::xywh(WIDTH - 130, 10, 120, 20), 1000 + shift(330) as usize, WHITE),
        Motion::Loop => c.text(Rect::xywh(100, 20, 700, 60), 2000 + shift(40) as usize % 7, GOLD),
        Motion::Comet => {}
    }
    for (i, item) in layout.items.iter().enumerate().take(shown.drawn) {
        let Some(r) = place(layout, shown, i) else { continue };
        let lit = shown.selected == Some(i);
        let inner = layout.label(r);
        let plain = if item.enabled { WHITE } else { 0xFF80_8080 };
        match layout.style {
            Style::Colour => c.text(inner, i, if lit { GOLD } else { plain }),
            Style::Bar | Style::Pulse => {
                let wave = (now / 40 % 6) as u32 * 0x0010_1010;
                let glow = if layout.style == Style::Pulse { GOLD - wave } else { GOLD };
                c.fill(r, if lit { glow } else { BLUE });
                c.text(inner, i, if lit { PANEL } else { plain });
            }
            Style::Pale | Style::Shaded => {
                c.fill(r, if lit { PALE } else { BLUE });
                if lit && layout.style == Style::Shaded {
                    for y in r.y0..r.y1 {
                        let shade = ((y - r.y0) * 24 / r.height()) as u32;
                        c.fill(Rect::new(r.x0, y, r.x1, y + 1), PALE - shade * 0x0001_0101);
                    }
                }
                c.text(inner, i, plain);
            }
            Style::Frame => {
                if lit {
                    c.fill(r, GOLD);
                    c.fill(Rect::new(r.x0 + 3, r.y0 + 3, r.x1 - 3, r.y1 - 3), PANEL);
                }
                c.text(inner, i, plain);
            }
            Style::Film if lit => c.fill(r, 0x90F0_F0F0),
            Style::Film => {}
            Style::Marker => {
                if lit {
                    c.text(Rect::xywh(r.x0 - 22, inner.y0, 16, inner.height()), 77, GOLD);
                }
                c.text(inner, i, plain);
            }
            Style::Grow => {
                let r = if lit { Rect::new(r.x0 - 6, r.y0 - 6, r.x1 + 6, r.y1 + 6) } else { r };
                c.fill(r, if lit { GOLD } else { BLUE });
                c.text(Rect::new(r.x0 + 8, r.y0 + 5, r.x1 - 8, r.y1 - 5), i, if lit { PANEL } else { plain });
            }
        }
    }
    if let (true, Some(i)) = (layout.describes, shown.selected) {
        // Some items have no description.
        if i % 3 != 1 {
            c.text(Rect::xywh(60, 90, 500 + i as i32 * 30, 18), 500 + i, WHITE);
        }
    }
    if layout.explains && shown.selected == Some(0) {
        c.fill(EXPLANATION, BLUE);
        for line in 0..3 {
            c.text(Rect::xywh(160, EXPLANATION.y0 + 10 + line * 22, 600, 14), 900 + line as usize, WHITE);
        }
    }
    if layout.motion == Motion::Comet {
        let x = shift(5) % (WIDTH + 200) - 100;
        let y = 150 + (x / 3) % 300;
        c.fill(Rect::xywh(x, y, 40, 40), 0xFFC0_40E0);
    }
}
