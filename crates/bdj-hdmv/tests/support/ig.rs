//! IG stream author.

use std::sync::Arc;

use bdj_hdmv::ig::{
    Bog, Button, Composition, CompositionState, Effect, Frames, Page, UiModel, NO_BUTTON,
};
use bdj_hdmv::uo::UoMask;

use super::cmd;

pub const PDS: u8 = 0x14;
pub const ODS: u8 = 0x15;
pub const ICS: u8 = 0x18;
pub const END: u8 = 0x80;
/// Leaves room for the PES header, whose length field is 16 bits too.
const MAX_SEGMENT: usize = 0xffe0;

/// A palette entry: index, Y, Cr, Cb, alpha.
pub type Entry = [u8; 5];

#[derive(Clone)]
pub struct Bitmap {
    pub id: u16,
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub fn solid(id: u16, width: u16, height: u16, color: u8) -> Self {
        Self::from_fn(id, width, height, |_, _| color)
    }

    pub fn from_fn(id: u16, width: u16, height: u16, f: impl Fn(u16, u16) -> u8) -> Self {
        let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        Self { id, width, height, pixels: pixels.map(|(x, y)| f(x, y)).collect() }
    }
}

/// Everything in one display set.
#[derive(Clone)]
pub struct Author {
    pub composition: Composition,
    pub palettes: Vec<(u8, Vec<Entry>)>,
    pub bitmaps: Vec<Bitmap>,
}

impl Author {
    /// One PES payload per segment.
    pub fn payloads(&self) -> Vec<Vec<u8>> {
        let mut out = fragments(ICS, &composition_head(&self.composition), &{
            with_length(&composition_data(&self.composition))
        });
        for (id, entries) in &self.palettes {
            let body: Vec<u8> = [*id, 0].into_iter().chain(entries.iter().flatten().copied()).collect();
            out.push(segment(PDS, &body));
        }
        for b in &self.bitmaps {
            let [hi, lo] = b.id.to_be_bytes();
            let mut data = Vec::new();
            data.extend(b.width.to_be_bytes());
            data.extend(b.height.to_be_bytes());
            data.extend(encode_rle(b));
            out.extend(fragments(ODS, &[hi, lo, 0], &with_length(&data)));
        }
        out.push(segment(END, &[]));
        out
    }
}

pub fn segment(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend((body.len() as u16).to_be_bytes());
    out.extend(body);
    out
}

/// Splits `data` over as many segments as it needs, each starting with `head`
/// and a sequence descriptor.
pub fn fragments(kind: u8, head: &[u8], data: &[u8]) -> Vec<Vec<u8>> {
    let chunks: Vec<_> = data.chunks(MAX_SEGMENT - head.len() - 1).collect();
    let last = chunks.len() - 1;
    let build = |(i, chunk): (usize, &&[u8])| {
        let sequence = u8::from(i == 0) << 7 | u8::from(i == last) << 6;
        segment(kind, &[head, &[sequence], chunk].concat())
    };
    chunks.iter().enumerate().map(build).collect()
}

fn with_length(data: &[u8]) -> Vec<u8> {
    [&(data.len() as u32).to_be_bytes()[1..], data].concat()
}

pub fn encode_rle(b: &Bitmap) -> Vec<u8> {
    let mut out = Vec::new();
    for line in b.pixels.chunks(b.width.into()) {
        for run in line.chunk_by(|a, b| a == b) {
            let (color, len) = (run[0], run.len());
            if color != 0 && len < 3 {
                out.extend(run);
                continue;
            }
            let color_flag = if color != 0 { 0x80 } else { 0 };
            out.push(0);
            if len < 0x40 {
                out.push(color_flag | len as u8);
            } else {
                out.extend([color_flag | 0x40 | (len >> 8) as u8, len as u8]);
            }
            if color != 0 {
                out.push(color);
            }
        }
        out.extend([0, 0]);
    }
    out
}

fn composition_head(c: &Composition) -> Vec<u8> {
    let state = match c.state {
        CompositionState::Normal => 0,
        CompositionState::AcquisitionPoint => 1,
        CompositionState::EpochStart => 2,
        CompositionState::EpochContinue => 3,
    };
    let mut out = Vec::new();
    out.extend(c.width.to_be_bytes());
    out.extend(c.height.to_be_bytes());
    out.push(c.frame_rate << 4);
    out.extend(c.number.to_be_bytes());
    out.push(state << 6);
    out
}

fn composition_data(c: &Composition) -> Vec<u8> {
    let popup = u8::from(c.ui_model == UiModel::Popup) << 6;
    let mut out = vec![popup];
    for timeout in [c.composition_timeout, c.selection_timeout] {
        out.extend(&timeout.unwrap_or(0).to_be_bytes()[3..]);
    }
    out.extend(&c.user_timeout.to_be_bytes()[1..]);
    out.push(c.pages.len() as u8);
    for p in &c.pages {
        out.extend([p.id, p.version]);
        out.extend(p.uo_mask.0.to_be_bytes());
        for effects in [&p.in_effects, &p.out_effects] {
            put_effects(&mut out, effects, c);
        }
        out.push(p.animation_frame_rate_code);
        out.extend(p.default_selected.to_be_bytes());
        out.extend(p.default_activated.to_be_bytes());
        out.extend([p.palette, p.bogs.len() as u8]);
        for bog in &p.bogs {
            out.extend(bog.default_valid.to_be_bytes());
            out.push(bog.buttons.len() as u8);
            bog.buttons.iter().for_each(|b| put_button(&mut out, b));
        }
    }
    out
}

fn put_effects(out: &mut Vec<u8>, effects: &[Effect], c: &Composition) {
    if effects.is_empty() {
        out.extend([0, 0]);
        return;
    }
    out.extend([1, 0, 0, 0, 0, 0]);
    out.extend(c.width.to_be_bytes());
    out.extend(c.height.to_be_bytes());
    out.push(effects.len() as u8);
    for e in effects {
        out.extend(&e.duration.to_be_bytes()[1..]);
        out.extend([e.palette, e.objects.len() as u8]);
        for o in &e.objects {
            out.extend(o.object.to_be_bytes());
            out.extend([0, u8::from(o.crop.is_some()) << 7]);
            out.extend(o.x.to_be_bytes());
            out.extend(o.y.to_be_bytes());
            if let Some(r) = o.crop {
                [r.x, r.y, r.w, r.h].iter().for_each(|v| out.extend((*v as u16).to_be_bytes()));
            }
        }
    }
}

fn put_button(out: &mut Vec<u8>, b: &Button) {
    let put = |out: &mut Vec<u8>, values: &[u16]| {
        values.iter().for_each(|v| out.extend(v.to_be_bytes()));
    };
    put(out, &[b.id, b.numeric]);
    out.push(u8::from(b.auto_action) << 7);
    put(out, &[b.x, b.y, b.up, b.down, b.left, b.right, b.normal.first, b.normal.last]);
    out.extend([u8::from(b.normal.repeat) << 7, b.selected_sound]);
    put(out, &[b.selected.first, b.selected.last]);
    out.extend([u8::from(b.selected.repeat) << 7, b.activated_sound]);
    put(out, &[b.activated.first, b.activated.last, b.commands.len() as u16]);
    b.commands.iter().for_each(|c| out.extend(cmd::encode(c)));
}

pub fn composition(pages: Vec<Page>) -> Composition {
    Composition {
        width: 320,
        height: 1080,
        frame_rate: 2,
        number: 0,
        state: CompositionState::EpochStart,
        ui_model: UiModel::AlwaysOn,
        composition_timeout: None,
        selection_timeout: None,
        user_timeout: 0,
        pages,
    }
}

/// A page whose buttons each have an overlap group of their own.
pub fn page(id: u8, buttons: Vec<Button>) -> Page {
    let bogs = buttons.into_iter().map(|b| bog(b.id, vec![b])).collect();
    Page {
        id,
        version: 0,
        uo_mask: UoMask::default(),
        in_effects: vec![],
        out_effects: vec![],
        animation_frame_rate_code: 0,
        default_selected: NO_BUTTON,
        default_activated: NO_BUTTON,
        palette: 0,
        bogs,
    }
}

pub fn bog(default_valid: u16, buttons: Vec<Button>) -> Bog {
    Bog { default_valid, buttons }
}

pub fn still(object: u16) -> Frames {
    frames(object, object, false)
}

pub fn frames(first: u16, last: u16, repeat: bool) -> Frames {
    Frames { first, last, repeat }
}

/// A button without neighbours, showing objects 1, 2 and 3 by state.
pub fn button(id: u16, x: u16, y: u16) -> Button {
    Button {
        id,
        numeric: 0xffff,
        auto_action: false,
        x,
        y,
        up: id,
        down: id,
        left: id,
        right: id,
        normal: still(1),
        selected: still(2),
        activated: still(3),
        selected_sound: 0xff,
        activated_sound: 0xff,
        commands: Arc::new([]),
    }
}
