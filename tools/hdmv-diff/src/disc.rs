//! Random discs.

use bdj_disc::bdmv::{HdmvCommand, MovieObjectFile};
use bdj_hdmv::ig::{Button, Composition, CompositionObject, Effect, Page, UiModel, NO_BUTTON};
use bdj_hdmv::vm::insn::*;
use bdj_hdmv::Rect;

use crate::rng::Rng;
use crate::support::cmd::{self, Op};
use crate::support::ig::{self, Author, Bitmap};
use crate::support::disc::movie;

pub const WIDTH: u16 = 160;
pub const HEIGHT: u16 = 96;
/// Overlap groups sit in a grid of cells and never reach outside their own.
const CELL: u16 = 32;
const COLUMNS: u16 = WIDTH / CELL;
const MAX_BITMAP: u32 = 24;
const BITMAPS: u32 = 24;
const MENUS: u32 = 3;

pub struct Disc {
    pub movie: MovieObjectFile,
    /// The menu of playlist n is at n.
    pub menus: Vec<Author>,
    pub flavour: Flavour,
}

/// What a disc's menus contain besides plain buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Flavour {
    /// Page transitions.
    Effects,
    /// Auto-action buttons.
    AutoActions,
    /// Both. How long an activated button shows then differs at any time, so
    /// only registers and events are comparable.
    Mixed,
    /// One-shot animations, comparable when they are over.
    Animations,
}

impl Flavour {
    fn has_effects(self) -> bool {
        matches!(self, Self::Effects | Self::Mixed)
    }

    fn has_auto_actions(self) -> bool {
        matches!(self, Self::AutoActions | Self::Mixed)
    }
}

impl Disc {
    pub fn random(rng: &mut Rng) -> Self {
        let flavour = rng.pick(&[
            Flavour::Effects,
            Flavour::AutoActions,
            Flavour::Mixed,
            Flavour::Animations,
        ]);
        let movie = movie((0..3).map(|i| object(rng, i)).collect());
        let menus = (0..MENUS).map(|_| menu(rng, flavour)).collect();
        Self { movie, menus, flavour }
    }
}

fn operand(rng: &mut Rng) -> Op {
    match rng.below(10) {
        0..5 => Op::Gpr(rng.below(8)),
        5 => Op::Psr(rng.pick(&[0, 1, 2, 3, 4, 6, 14, 31, 60])),
        6 => Op::Imm(rng.next()),
        _ => Op::Imm(rng.below(40)),
    }
}

/// A command that only touches registers.
fn register_command(rng: &mut Rng) -> HdmvCommand {
    match rng.below(10) {
        0..6 => {
            let opt = rng.range(MOVE.into(), SHR.into()) as u8;
            let dst = if rng.chance(95) { Op::Gpr(rng.below(8)) } else { operand(rng) };
            let src = if opt == SWAP { Op::Gpr(rng.below(8)) } else { operand(rng) };
            cmd::set(opt, dst, src)
        }
        6..9 => cmd::compare(rng.range(BC.into(), LT.into()) as u8, operand(rng), operand(rng)),
        _ => {
            let opt = rng.pick(&[SET_STREAM, SET_SEC_STREAM, SET_OUTPUT_MODE, SET_PSR103]);
            let word = |rng: &mut Rng| match rng.chance(50) {
                true => Op::Imm(rng.next()),
                false => Op::Gpr((rng.next() & 0xf000_f000) | rng.below(8) << 16 | rng.below(8)),
            };
            if matches!(opt, SET_STREAM | SET_SEC_STREAM) {
                cmd::system(opt, word(rng), word(rng))
            } else {
                cmd::system(opt, operand(rng), Op::Nil)
            }
        }
    }
}

fn nop() -> HdmvCommand {
    let mut nop = cmd::brk();
    nop.branch = NOP;
    nop
}

fn object(rng: &mut Rng, id: u32) -> Vec<HdmvCommand> {
    let mut out = Vec::new();
    for _ in 0..rng.range(1, 4) {
        for _ in 0..rng.below(12) {
            out.push(register_command(rng));
        }
        if rng.chance(20) {
            out.push(cmd::goto(out.len() as u32 + rng.range(1, 3)));
        }
        if rng.chance(20) {
            let on = |rng: &mut Rng| Op::Imm(u32::from(rng.chance(50)) << 31 | rng.range(1, 4));
            out.push(cmd::system(SET_BUTTON_PAGE, on(rng), on(rng)));
        }
        // Later objects only: calls among them cannot loop.
        if id < 2 && rng.chance(20) {
            out.push(cmd::jump(CALL_OBJECT, rng.range(id + 1, 2)));
            out.push(nop());
        }
        if id < 2 && rng.chance(8) {
            let title = rng.range(id + 2, 3);
            out.push(cmd::jump(rng.pick(&[JUMP_TITLE, CALL_TITLE]), title));
            out.push(nop());
        }
        let playlist = rng.below(MENUS);
        out.push(match rng.below(4) {
            0 => cmd::play_at(PLAY_PL_PI, playlist, rng.below(9)),
            1 => cmd::play_at(PLAY_PL_PM, playlist, rng.below(9)),
            _ => cmd::play(playlist),
        });
    }
    if rng.chance(50) {
        out.push(cmd::resume());
    }
    out
}

fn menu(rng: &mut Rng, flavour: Flavour) -> Author {
    let pages = rng.range(1, 3) as u8;
    let mut composition = Composition {
        width: WIDTH,
        height: HEIGHT,
        ..ig::composition((0..pages).map(|id| page(rng, id, pages, flavour)).collect())
    };
    if rng.chance(30) {
        composition.ui_model = UiModel::Popup;
    }
    let palette = |rng: &mut Rng, id| {
        let entries = (0..12)
            .map(|i| {
                let c = |rng: &mut Rng| rng.range(16, 235) as u8;
                [i, c(rng), c(rng), c(rng), rng.pick(&[0, 90, 255, 255, 255])]
            })
            .collect();
        (id, entries)
    };
    Author {
        composition,
        palettes: vec![palette(rng, 0), palette(rng, 1)],
        bitmaps: (1..=BITMAPS).map(|id| bitmap(rng, id as u16)).collect(),
    }
}

fn bitmap(rng: &mut Rng, id: u16) -> Bitmap {
    let (width, height) = (rng.range(1, MAX_BITMAP) as u16, rng.range(1, MAX_BITMAP) as u16);
    let mut color = 0;
    let pixels = (0..width as usize * height as usize)
        .map(|_| {
            if rng.chance(25) {
                color = rng.below(12) as u8;
            }
            color
        })
        .collect();
    Bitmap { id, width, height, pixels }
}

fn page(rng: &mut Rng, id: u8, pages: u8, flavour: Flavour) -> Page {
    let mut cells: Vec<u16> = (0..COLUMNS * (HEIGHT / CELL)).collect();
    let groups = rng.range(1, 6);
    let mut next_id = 1;
    let mut ids = Vec::new();
    let mut bogs = Vec::new();
    for _ in 0..groups {
        let cell = cells.remove(rng.below(cells.len() as u32) as usize);
        let (x, y) = (cell % COLUMNS * CELL, cell / COLUMNS * CELL);
        let buttons: Vec<_> = (0..rng.range(1, 3))
            .map(|_| {
                next_id += 1;
                ids.push(next_id - 1);
                let (dx, dy) = (rng.below(8) as u16, rng.below(8) as u16);
                look(rng, ig::button(next_id - 1, x + dx, y + dy), flavour)
            })
            .collect();
        let default_valid = if rng.chance(85) { rng.pick(&buttons).id } else { NO_BUTTON };
        bogs.push(ig::bog(default_valid, buttons));
    }
    let numbered = bogs.iter_mut().enumerate();
    for (group, button) in numbered.flat_map(|(i, b)| b.buttons.iter_mut().map(move |b| (i, b))) {
        for link in [&mut button.up, &mut button.down, &mut button.left, &mut button.right] {
            *link = rng.pick(&ids);
        }
        if rng.chance(30) {
            button.numeric = group as u16;
            button.selected_sound = 0xff;
        }
        // Forward only, so that auto actions cannot chase each other for ever.
        button.auto_action = flavour.has_auto_actions() && rng.chance(20);
        button.commands = program(rng, button, &ids, id, pages).into();
    }
    let effects = |rng: &mut Rng| match flavour.has_effects() && rng.chance(40) {
        true => (0..rng.range(1, 3)).map(|_| effect(rng)).collect(),
        false => vec![],
    };
    Page {
        in_effects: effects(rng),
        out_effects: effects(rng),
        default_selected: if rng.chance(60) { rng.pick(&ids) } else { NO_BUTTON },
        palette: rng.below(2) as u8,
        bogs,
        ..ig::page(id, vec![])
    }
}

fn look(rng: &mut Rng, mut button: Button, flavour: Flavour) -> Button {
    let frames = |rng: &mut Rng, optional: bool| {
        if optional && rng.chance(15) {
            return ig::still(0xffff);
        }
        let first = rng.range(1, BITMAPS - 3) as u16;
        let last = if flavour == Flavour::Animations && rng.chance(40) { first + rng.below(4) as u16 } else { first };
        ig::frames(first, last, false)
    };
    button.normal = frames(rng, true);
    button.selected = frames(rng, false);
    button.activated = ig::still(rng.range(1, BITMAPS) as u16);
    button.selected_sound = rng.pick(&[0xff, 1, 2]);
    button.activated_sound = rng.pick(&[0xff, 3, 4]);
    button
}

fn effect(rng: &mut Rng) -> Effect {
    let object = |rng: &mut Rng| CompositionObject {
        object: rng.range(1, BITMAPS) as u16,
        x: rng.below(130) as u16,
        y: rng.below(70) as u16,
        crop: rng.chance(30).then_some(Rect::new(0, 0, 1, 1)),
    };
    Effect {
        duration: rng.range(1, 20) * 1000,
        palette: rng.below(2) as u8,
        objects: (0..rng.range(0, 3)).map(|_| object(rng)).collect(),
    }
}

fn program(rng: &mut Rng, button: &Button, ids: &[u16], page: u8, pages: u8) -> Vec<HdmvCommand> {
    let mut out = vec![nop()];
    for _ in 0..rng.below(4) {
        out.push(register_command(rng));
        if rng.chance(20) {
            out.push(cmd::disable(rng.pick(ids).into()));
        }
    }
    let other = rng.pick(ids);
    if rng.chance(30) && other != button.id && !button.auto_action {
        out.push(cmd::enable(other.into()));
        return out;
    }
    let flag = |rng: &mut Rng| u32::from(rng.chance(70)) << 31;
    let last = if button.auto_action { page + 1 } else { 0 };
    match rng.below(if button.auto_action { 3 } else { 12 }) {
        0..3 if last < pages => {
            let target = rng.range(last.into(), pages.into());
            let skip = u32::from(rng.chance(40)) << 30;
            let select = if button.auto_action { 0 } else { flag(rng) | u32::from(rng.pick(ids)) };
            let to = Op::Imm(1 << 31 | skip | target);
            out.push(cmd::system(SET_BUTTON_PAGE, Op::Imm(select), to));
        }
        3 => out.push(cmd::set_button(rng.pick(ids).into())),
        4 => out.push(cmd::system(POPUP_OFF, Op::Nil, Op::Nil)),
        5 => out.push(cmd::system(rng.pick(&[STILL_ON, STILL_OFF]), Op::Nil, Op::Nil)),
        6 => out.push(cmd::link(rng.pick(&[LINK_PI, LINK_MK]), rng.below(9))),
        7 => out.push(cmd::terminate()),
        8 => out.push(cmd::jump(rng.pick(&[JUMP_OBJECT, CALL_OBJECT]), rng.below(4))),
        9 => out.push(cmd::play(1)),
        _ => {}
    }
    out
}
