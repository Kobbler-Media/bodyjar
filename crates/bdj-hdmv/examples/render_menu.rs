//! Authors a small two-page menu, drives it like a player would and writes a PNG
//! after each step, composited over a stand-in for the video.
//!
//!     cargo run -p bdj-hdmv --example render_menu -- OUT_DIR

#[allow(dead_code)]
#[path = "../tests/support/mod.rs"]
mod support;

use std::path::PathBuf;

use bdj_graphics::font::FontDb;
use bdj_graphics::png::encode_rgba;
use bdj_hdmv::ig::{Button, Composition, CompositionObject, Effect, Page};
use bdj_hdmv::vm::insn::JUMP_OBJECT;
use bdj_hdmv::{HdmvSession, IgTiming, Key, Rect, SessionEvent};

use support::cmd;
use support::disc::{hdmv, index, movie};
use support::ig::{self, Author, Bitmap, Entry};

const WIDTH: u16 = 1280;
const HEIGHT: u16 = 720;
const FRAME: i64 = 3750;
const TITLE: u16 = 900;
const SELECT_SOUND: u8 = 1;
const ACTIVATE_SOUND: u8 = 2;

/// Each style is a palette ramp of this many steps from its fill to its text.
const RAMP: u8 = 16;

#[derive(Clone, Copy)]
enum Style {
    Title,
    Normal,
    Selected,
    Activated,
}

/// Fill and text colour by style, as 0xAARRGGBB.
const STYLES: [(u32, u32); 4] = [
    (0x00ff_ffff, 0xffff_ffff),
    (0xb018_2a44, 0xffd4_dcea),
    (0xffe0_7a1f, 0xffff_ffff),
    (0xffff_f3e2, 0xffa8_4c00),
];

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("usage: render_menu OUT_DIR"));
    std::fs::create_dir_all(&out).expect("create the output directory");

    // First play loops the menu; object 1 plays the film from a chapter.
    let objects = vec![vec![cmd::play(1), cmd::goto(0)], vec![cmd::play(100)]];
    let mut session = HdmvSession::new(index(hdmv(0), hdmv(0), vec![]), movie(objects));
    session.play_first().expect("the disc has a first play object");
    println!("{:?}", session.take_events());

    session.begin_ig_stream(IgTiming::AtPts);
    for payload in menu().payloads() {
        session.feed_ig(&payload, 9000);
    }

    let mut now = 0;
    let mut step = |name: &str, frames: i64, act: &dyn Fn(&mut HdmvSession)| {
        act(&mut session);
        now += frames * FRAME;
        session.tick(now, Some(now));
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, frame(&session)).expect("write the frame");
        let dirty = session.take_dirty();
        let events: Vec<SessionEvent> = session.take_events();
        println!("{name}: {} dirty rects, {events:?}", dirty.len());
    };
    step("1-main", 3, &|_| {});
    step("2-down", 0, &|s| assert!(s.key(Key::Down)));
    step("3-activated", 0, &|s| assert!(s.key(Key::Down) && s.key(Key::Enter)));
    step("4-transition", 0, &|s| assert!(s.key(Key::Up) && s.key(Key::Enter)));
    step("5-chapters", 16, &|_| {});
    step("6-touch", 0, &|s| {
        let target = s.buttons()[4].rect;
        assert!(s.select_at(target.x + target.w / 2, target.y + target.h / 2));
    });
    step("7-film", 1, &|s| assert!(s.key(Key::Enter)));
}

/// The overlay over a gradient, as straight-alpha source-over.
fn frame(session: &HdmvSession) -> Vec<u8> {
    let canvas = session.canvas();
    let (width, height) = (canvas.width(), canvas.height());
    let mut rgba = Vec::with_capacity(canvas.pixels().len() * 4);
    for (i, pixel) in canvas.pixels().iter().enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let video = [20 + 60 * y / height, 60 + 70 * x / width, 90 + 80 * (height - y) / height];
        let [alpha, over @ ..] = pixel.to_be_bytes().map(u32::from);
        let blend = |c: usize| ((over[c] * alpha + video[c] * (255 - alpha)) / 255) as u8;
        rgba.extend([blend(0), blend(1), blend(2), 255]);
    }
    encode_rgba(width, height, &rgba)
}

fn menu() -> Author {
    let mut art = Art { fonts: FontDb::new(), bitmaps: Vec::new() };
    let pages = vec![main_page(&mut art), chapter_page(&mut art)];
    Author {
        composition: Composition { width: WIDTH, height: HEIGHT, ..ig::composition(pages) },
        palettes: vec![(0, palette())],
        bitmaps: art.bitmaps,
    }
}

fn main_page(art: &mut Art) -> Page {
    let play = cmd::jump(JUMP_OBJECT, 1);
    let entries = [("Play Film", play), ("Chapters", cmd::set_page(1)), ("Languages", cmd::brk())];
    let mut buttons = vec![art.title("The Long Harbour", TITLE)];
    for (i, (label, command)) in entries.into_iter().enumerate() {
        let id = i as u16 + 1;
        let mut b = art.button(id, 90, 300 + 100 * i as u16, 360, 76, 34, label);
        b.up = id.max(2) - 1;
        b.down = (id + 1).min(3);
        b.commands = vec![command].into();
        buttons.push(b);
    }
    Page { default_selected: 1, ..ig::page(0, buttons) }
}

fn chapter_page(art: &mut Art) -> Page {
    let mut buttons = vec![art.title("Chapters", TITLE + 1)];
    for i in 0..6 {
        let id = i + 1;
        let (x, y) = (90 + i % 3 * 370, 250 + i / 3 * 190);
        let mut b = art.button(10 + id, x, y, 340, 160, 48, &id.to_string());
        b.numeric = id;
        b.left = 10 + id.max(2) - 1;
        b.right = 10 + (id + 1).min(6);
        b.up = 10 + if id > 3 { id - 3 } else { id };
        b.down = 10 + (id + 3).min(6);
        b.commands = vec![cmd::mov(1, id.into()), cmd::jump(JUMP_OBJECT, 1)].into();
        buttons.push(b);
    }
    // The title wipes in from the left.
    let in_effects = (1..=4)
        .map(|step| Effect {
            duration: 2 * FRAME as u32,
            palette: 0,
            objects: vec![CompositionObject {
                object: TITLE + 1,
                x: 90,
                y: 110,
                crop: Some(Rect::new(0, 0, 90 * step, 90)),
            }],
        })
        .collect();
    Page { default_selected: 11, in_effects, ..ig::page(1, buttons) }
}

struct Art {
    fonts: FontDb,
    bitmaps: Vec<Bitmap>,
}

impl Art {
    /// A heading: a button without a selected look cannot be selected.
    fn title(&mut self, text: &str, id: u16) -> Button {
        self.label(id, 1000, 90, 72, text, Style::Title);
        let mut b = ig::button(id, 90, 110);
        (b.normal, b.selected, b.activated) = (ig::still(id), ig::still(0xffff), ig::still(0xffff));
        b
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, id: u16, x: u16, y: u16, w: u16, h: u16, size: i32, text: &str) -> Button {
        let looks = [Style::Normal, Style::Selected, Style::Activated];
        let [normal, selected, activated] = looks.map(|style| {
            let object = id * 10 + style as u16;
            self.label(object, w, h, size, text, style);
            ig::still(object)
        });
        Button {
            normal,
            selected,
            activated,
            selected_sound: SELECT_SOUND,
            activated_sound: ACTIVATE_SOUND,
            ..ig::button(id, x, y)
        }
    }

    fn label(&mut self, id: u16, width: u16, height: u16, size: i32, text: &str, style: Style) {
        let face = self.fonts.face("sansserif", 1);
        let base = style as u8 * RAMP + 1;
        let mut bitmap = Bitmap::solid(id, width, height, base);
        let is_title = matches!(style, Style::Title);
        let advance = self.fonts.string_advance(&face, size, text);
        let mut pen = if is_title { 0 } else { (i32::from(width) - advance) / 2 };
        let line = self.fonts.line_px(&face, size);
        let baseline = (i32::from(height) + line.ascent - line.descent) / 2;
        for ch in text.chars() {
            if let Some(glyph) = self.fonts.glyph(&face, size, ch) {
                for (i, &coverage) in glyph.alpha.iter().enumerate() {
                    let x = pen + glyph.left + (i as u32 % glyph.width) as i32;
                    let y = baseline - glyph.top + (i as u32 / glyph.width) as i32;
                    if (0..width.into()).contains(&x) && (0..height.into()).contains(&y) {
                        let at = y as usize * width as usize + x as usize;
                        let level = coverage / (255 / (RAMP - 1));
                        bitmap.pixels[at] = bitmap.pixels[at].max(base + level.min(RAMP - 1));
                    }
                }
            }
            pen += self.fonts.advance(&face, size, ch).unwrap_or(0);
        }
        self.bitmaps.push(bitmap);
    }
}

fn palette() -> Vec<Entry> {
    let mut entries = Vec::new();
    for (style, (fill, text)) in STYLES.into_iter().enumerate() {
        let (fill, text) = (fill.to_be_bytes(), text.to_be_bytes());
        for step in 0..RAMP {
            let mix = |i: usize| {
                let (from, to) = (f64::from(fill[i]), f64::from(text[i]));
                from + (to - from) * f64::from(step) / f64::from(RAMP - 1)
            };
            let index = style as u8 * RAMP + step + 1;
            entries.push(ycbcr(index, mix(1), mix(2), mix(3), mix(0)));
        }
    }
    entries
}

/// BT.709 limited range, the matrix a 720-line menu is authored in.
fn ycbcr(index: u8, r: f64, g: f64, b: f64, alpha: f64) -> Entry {
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let y = 16.0 + luma * 219.0 / 255.0;
    let cr = 128.0 + (r - luma) / 1.5748 * 224.0 / 255.0;
    let cb = 128.0 + (b - luma) / 1.8556 * 224.0 / 255.0;
    let [y, cr, cb, alpha] = [y, cr, cb, alpha].map(|v| v.round() as u8);
    [index, y, cr, cb, alpha]
}
