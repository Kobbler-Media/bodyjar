//! A bar whose items open pages above it, as the menus of most films have them.

use super::sim::{draw, DRAWN, Canvas, Layout, Shown, Style, BLUE, GOLD, HEIGHT, WHITE, WIDTH};
use super::{Cancelled, Eye, Key, Stage};
use crate::awt2d::geom::Rect;

const CYAN: u32 = 0xFF20_D0F0;
/// How long a page takes to appear.
const LOADS: u64 = 300;
/// How long the bar stays when all of the menu closes.
const CLOSES: u64 = 450;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    Language(usize),
    Opened(usize),
    Item(usize, usize),
}

/// What is highlighted: an item of the bar, and on the page it opened, if that is there yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    /// The language highlighted on the page before the bar, while that is there.
    language: Option<usize>,
    pub bar: usize,
    pub page: Option<usize>,
    is_open: bool,
    /// Whether the menu is closed altogether.
    is_gone: bool,
}

pub struct Nested {
    pub now: u64,
    pub at: At,
    pub chosen: Vec<Chosen>,
    /// How many keys were pressed.
    pub keys: usize,
    /// Whether the popup key closes a page.
    pub closes: bool,
    /// Whether the popup key closes the bar too, after the page.
    pub closes_all: bool,
    /// Whether UP opens a page without a sign that it will.
    pub silent: bool,
    /// Whether a page is drawn straight onto the film, and little of it.
    pub is_slight: bool,
    has_backdrop: bool,
    languages: Layout,
    bar: Layout,
    page: Layout,
    due: Vec<(u64, At)>,
    pixels: Vec<i32>,
    painted: bool,
}

impl Nested {
    pub fn new(closes: bool) -> Nested {
        let mut bar = Layout::grid(4, 1, (150, 34), (60, 0), Style::Colour);
        let mut page = Layout::grid(2, 6, (200, 26), (80, 10), Style::Colour);
        for item in bar.items.iter_mut() {
            item.rect = item.rect.translate(0, 30);
        }
        for item in page.items.iter_mut() {
            item.rect = item.rect.translate(40, -80);
        }
        let mut new = Nested {
            now: 1000,
            at: At { language: None, bar: 0, page: None, is_open: false, is_gone: false },
            chosen: Vec::new(),
            keys: 0,
            closes,
            closes_all: false,
            silent: false,
            is_slight: false,
            has_backdrop: false,
            languages: Layout::grid(2, 3, (300, 40), (40, 20), Style::Colour),
            bar,
            page,
            due: Vec::new(),
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
            painted: true,
        };
        new.paint();
        new
    }

    /// A menu that pops up over a film, and leaves the same way.
    pub fn over_film() -> Nested {
        Nested { closes_all: true, ..Nested::new(true) }
    }

    /// A bar that goes round, and where UP shows nothing until the page is there.
    pub fn silent() -> Nested {
        let mut new = Nested::new(true);
        new.silent = true;
        new.bar.wraps = true;
        new
    }

    /// A bar whose pages are a few lines of text, so that little changes when one opens.
    pub fn slight() -> Nested {
        let mut new = Nested::new(true);
        new.is_slight = true;
        new.page = Layout::grid(1, 4, (200, 26), (0, 10), Style::Colour);
        for item in new.page.items.iter_mut() {
            item.rect = item.rect.translate(560, -80);
        }
        new
    }

    /// The bar comes after a choice of language, which is part of the film but for its highlight.
    pub fn after_languages() -> Nested {
        let mut new = Nested::new(true);
        new.at.language = Some(0);
        new.has_backdrop = true;
        new.paint();
        new
    }

    pub fn language(&self, n: usize) -> Rect {
        self.languages.items[n].rect
    }

    pub fn page_items(&self) -> usize {
        self.page.items.len()
    }

    pub fn bar_item(&self, n: usize) -> Rect {
        self.bar.items[n].rect
    }

    pub fn page_item(&self, n: usize) -> Rect {
        self.page.items[n].rect
    }

    pub fn rest(&mut self) {
        let until = self.now + 1000;
        while self.now < until {
            let _ = self.wait(until);
        }
    }

    fn paint(&mut self) {
        let mut canvas = Canvas { pixels: &mut self.pixels };
        canvas.fill(Rect::new(0, 0, WIDTH, HEIGHT), 0);
        self.painted = true;
        if self.at.is_gone {
            return;
        }
        if let Some(language) = self.at.language {
            canvas.fill(self.languages.items[language].rect, GOLD);
            return;
        }
        if self.has_backdrop {
            canvas.fill(Rect::new(0, 460, WIDTH, HEIGHT), BLUE);
        }
        let of = |shown: Option<usize>| Shown { selected: shown, top: 0, drawn: DRAWN };
        draw(&self.bar, &of((!self.at.is_open).then_some(self.at.bar)), self.now, &mut canvas);
        if self.at.is_open {
            canvas.text(inner(self.bar.items[self.at.bar].rect), self.at.bar, CYAN);
        }
        if let Some(selected) = self.at.page {
            if !self.is_slight {
                canvas.fill(Rect::new(60, 90, 800, 440), BLUE);
            }
            for (i, item) in self.page.items.iter().enumerate() {
                let label = 100 * (self.at.bar + 1) + i;
                canvas.text(inner(item.rect), label, if i == selected { GOLD } else { WHITE });
            }
        }
    }

    fn key(&mut self, key: Key) {
        let at = self.due.last().map_or(self.at, |d| d.1);
        let soon = self.now + 5;
        let bar = At { page: None, is_open: false, ..at };
        if let Some(language) = at.language {
            match key {
                Key::Popup => {}
                Key::Enter => {
                    self.chosen.push(Chosen::Language(language));
                    self.due.push((soon, At { language: None, ..at }));
                }
                _ => self.due.push((soon, At { language: Some(self.languages.step(language, key)), ..at })),
            }
            return;
        }
        match (key, at.page) {
            (Key::Popup, _) if at.is_gone => self.due.push((soon, At { is_gone: false, bar: 0, ..bar })),
            (_, _) if at.is_gone => {}
            (Key::Popup, _) if !self.closes => {}
            (Key::Popup, _) if self.closes_all => {
                self.due.push((soon, bar));
                self.due.push((soon + CLOSES, At { is_gone: true, ..bar }));
            }
            (Key::Popup, _) => self.due.push((soon, bar)),
            (Key::Enter, Some(item)) => self.chosen.push(Chosen::Item(at.bar, item)),
            (Key::Down, Some(item)) if item + (if self.is_slight { 1 } else { 2 }) >= self.page.items.len() => self.due.push((soon, bar)),
            (_, Some(item)) => {
                let to = self.page.step(item, key);
                self.due.push((soon, At { page: Some(to), ..at }));
            }
            (_, None) if at.is_open => {}
            (Key::Enter | Key::Up, None) => {
                if key == Key::Enter {
                    self.chosen.push(Chosen::Opened(at.bar));
                }
                if key == Key::Enter || !self.silent {
                    self.due.push((soon, At { is_open: true, ..at }));
                }
                self.due.push((soon + LOADS, At { is_open: true, page: Some(0), ..at }));
            }
            (_, None) => self.due.push((soon, At { bar: self.bar.step(at.bar, key), ..at })),
        }
    }
}

fn inner(r: Rect) -> Rect {
    Rect::new(r.x0 + 8, r.y0 + 5, r.x1 - 8, r.y1 - 5)
}

impl Stage for Nested {
    fn now(&self) -> u64 {
        self.now
    }

    fn wait(&mut self, until: u64) -> Result<(), Cancelled> {
        match self.due.first() {
            Some((at, _)) if *at <= until => {
                let (at, shown) = self.due.remove(0);
                self.now = at.max(self.now);
                self.at = shown;
                self.paint();
            }
            _ => self.now = until.max(self.now + 1),
        }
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
        self.keys += 1;
        self.key(key);
        Ok(true)
    }
}
