//! Presentation Graphics: bitmap subtitles, from PES payloads to a plane.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use crate::canvas::{Canvas, Rect};
use crate::ig::{segments, ColorMatrix, IgError, IgObject, Joiner, Palette, Reader};

const PALETTE: u8 = 0x14;
const OBJECT: u8 = 0x15;
const COMPOSITION: u8 = 0x16;
const WINDOWS: u8 = 0x17;
const END: u8 = 0x80;

const EPOCH_START: u8 = 0x80;
const CROPPED: u8 = 0x80;
const FORCED: u8 = 0x40;

/// One subtitle change: what the plane holds from `pts` on.
#[derive(Debug)]
struct Screen {
    pts: i64,
    width: u16,
    height: u16,
    palette: u8,
    parts: Vec<Part>,
}

#[derive(Debug)]
struct Part {
    object: u16,
    forced: bool,
    x: u32,
    y: u32,
    crop: Option<Rect>,
}

#[derive(Debug)]
struct Ready {
    screen: Screen,
    palettes: BTreeMap<u8, Palette>,
    objects: BTreeMap<u16, Arc<IgObject>>,
}

/// Decodes one subtitle stream and paints it when it is due.
#[derive(Debug, Default)]
pub struct Subtitles {
    current: Option<Screen>,
    palettes: BTreeMap<u8, Palette>,
    objects: BTreeMap<u16, Arc<IgObject>>,
    joiner: Joiner,
    waiting: VecDeque<Ready>,
    canvas: Canvas,
    drawn: Vec<Rect>,
    shown_pts: i64,
}

impl Subtitles {
    /// Feeds one PES payload. Returns the segments that had to be skipped.
    pub fn feed(&mut self, payload: &[u8], pts: i64) -> Vec<IgError> {
        segments(payload)
            .filter_map(|s| s.and_then(|(kind, body)| self.segment(kind, body, pts)).err())
            .collect()
    }

    /// Paints what is due at `pts`. With `hidden` only forced subtitles show.
    pub fn tick(&mut self, pts: i64, hidden: bool) {
        while self.waiting.front().is_some_and(|next| next.screen.pts <= pts) {
            if let Some(next) = self.waiting.pop_front() {
                self.paint(next, hidden);
            }
        }
    }

    /// Forgets the stream and clears the plane: after a jump or a stream change.
    pub fn reset(&mut self) {
        self.current = None;
        self.palettes.clear();
        self.objects.clear();
        self.joiner = Joiner::default();
        self.waiting.clear();
        self.erase();
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn repaint(&mut self) {
        self.canvas.repaint();
    }

    pub fn take_dirty(&mut self) -> Vec<Rect> {
        self.canvas.take_dirty()
    }

    /// Whether there is anything on the plane.
    pub fn is_visible(&self) -> bool {
        !self.drawn.is_empty()
    }

    /// When the plane's present contents became due.
    pub fn shown_pts(&self) -> i64 {
        self.shown_pts
    }

    fn segment(&mut self, kind: u8, body: &[u8], pts: i64) -> Result<(), IgError> {
        match kind {
            COMPOSITION => {
                self.current = None;
                let (screen, state) = Screen::parse(body, pts)?;
                if state == EPOCH_START {
                    self.palettes.clear();
                    self.objects.clear();
                }
                self.current = Some(screen);
            }
            PALETTE => {
                let id = *body.first().ok_or(IgError::Truncated)?;
                let palette = Palette::parse(body, self.palettes.get(&id))?;
                self.palettes.insert(id, palette);
            }
            OBJECT => {
                if let Some((body, _)) = self.joiner.join(kind, body, pts, IgObject::SEQUENCE_AT)? {
                    let object = IgObject::parse(&body)?;
                    self.objects.insert(object.id, Arc::new(object));
                }
            }
            WINDOWS => {}
            END => {
                if let Some(screen) = self.current.take() {
                    self.waiting.push_back(Ready {
                        screen,
                        palettes: self.palettes.clone(),
                        objects: self.objects.clone(),
                    });
                }
            }
            other => return Err(IgError::UnknownSegment(other)),
        }
        Ok(())
    }

    fn erase(&mut self) {
        for rect in std::mem::take(&mut self.drawn) {
            self.canvas.clear(rect);
            self.canvas.mark_dirty(rect);
        }
    }

    fn paint(&mut self, ready: Ready, hidden: bool) {
        let Ready { screen, palettes, objects } = ready;
        self.shown_pts = screen.pts;
        self.erase();
        let Some(palette) = palettes.get(&screen.palette) else { return };
        let lut = palette.lut(ColorMatrix::for_height(screen.height));
        for part in screen.parts.iter().filter(|p| p.forced || !hidden) {
            let Some(object) = objects.get(&part.object) else { continue };
            self.canvas.resize(screen.width.into(), screen.height.into());
            let whole = Rect::new(0, 0, object.width.into(), object.height.into());
            let crop = part.crop.map_or(whole, |c| c.intersect(&whole));
            let area = Rect::new(part.x, part.y, crop.w, crop.h);
            object.runs(|run| {
                let run_part = Rect::new(run.x, run.y, run.len, 1).intersect(&crop);
                if !run_part.is_empty() {
                    let (x, y) = (part.x + run_part.x - crop.x, part.y + run_part.y - crop.y);
                    self.canvas.fill_run(&area, x, y, run_part.w, lut[run.color as usize]);
                }
            });
            self.canvas.mark_dirty(area);
            self.drawn.push(area);
        }
    }
}

impl Screen {
    /// Also returns the composition state.
    fn parse(body: &[u8], pts: i64) -> Result<(Self, u8), IgError> {
        let mut r = Reader::new(body);
        let (width, height) = (r.u16()?, r.u16()?);
        let _frame_rate = r.u8()?;
        let _number = r.u16()?;
        let state = r.u8()? & 0xc0;
        let _palette_only = r.u8()?;
        let palette = r.u8()?;
        let parts = r.list(|r| {
            let object = r.u16()?;
            let _window = r.u8()?;
            let flags = r.u8()?;
            let (x, y) = (r.u16()?.into(), r.u16()?.into());
            let crop = if flags & CROPPED != 0 {
                let [cx, cy, cw, ch] = [r.u16()?, r.u16()?, r.u16()?, r.u16()?].map(u32::from);
                Some(Rect::new(cx, cy, cw, ch))
            } else {
                None
            };
            Ok(Part { object, forced: flags & FORCED != 0, x, y, crop })
        })?;
        Ok((Self { pts, width, height, palette, parts }, state))
    }
}
