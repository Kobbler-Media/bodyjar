use std::sync::Arc;

use bdj_disc::bdmv::HdmvCommand;

use super::reader::Reader;
use super::IgError;
use crate::canvas::Rect;
use crate::uo::UoMask;

/// The button reference that means "none".
pub const NO_BUTTON: u16 = 0xffff;
const NO_OBJECT: u16 = 0xffff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositionState {
    /// An update to the current epoch.
    Normal,
    /// A repeat of everything needed to join the epoch here.
    AcquisitionPoint,
    EpochStart,
    /// The previous clip's epoch goes on.
    EpochContinue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiModel {
    AlwaysOn,
    Popup,
}

#[derive(Clone, Debug)]
pub struct Composition {
    pub width: u16,
    pub height: u16,
    /// The video frame rate code (1 = 23.976 ... 7 = 59.94).
    pub frame_rate: u8,
    pub number: u16,
    pub state: CompositionState,
    pub ui_model: UiModel,
    /// PTS at which the menu disappears.
    pub composition_timeout: Option<i64>,
    /// PTS at which selection ends and the default activation fires.
    pub selection_timeout: Option<i64>,
    /// Inactivity limit in 90 kHz ticks, 0 for none.
    pub user_timeout: u32,
    pub pages: Vec<Page>,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub id: u8,
    pub version: u8,
    pub uo_mask: UoMask,
    pub in_effects: Vec<Effect>,
    pub out_effects: Vec<Effect>,
    pub animation_frame_rate_code: u8,
    pub default_selected: u16,
    pub default_activated: u16,
    pub palette: u8,
    pub bogs: Vec<Bog>,
}

#[derive(Clone, Debug)]
pub struct Effect {
    /// 90 kHz ticks.
    pub duration: u32,
    pub palette: u8,
    pub objects: Vec<CompositionObject>,
}

#[derive(Clone, Debug)]
pub struct CompositionObject {
    pub object: u16,
    pub x: u16,
    pub y: u16,
    /// The part of the object to show, all of it when absent.
    pub crop: Option<Rect>,
}

/// A button overlap group: at most one of its buttons is enabled at a time.
#[derive(Clone, Debug)]
pub struct Bog {
    pub default_valid: u16,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug)]
pub struct Button {
    pub id: u16,
    /// The number that selects this button, 0xffff for none.
    pub numeric: u16,
    pub auto_action: bool,
    pub x: u16,
    pub y: u16,
    pub up: u16,
    pub down: u16,
    pub left: u16,
    pub right: u16,
    pub normal: Frames,
    pub selected: Frames,
    pub activated: Frames,
    pub selected_sound: u8,
    pub activated_sound: u8,
    pub commands: Arc<[HdmvCommand]>,
}

/// The object ids that show one button state, animated when there are several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frames {
    pub first: u16,
    pub last: u16,
    pub repeat: bool,
}

impl Frames {
    pub fn is_none(&self) -> bool {
        self.first == NO_OBJECT
    }

    pub fn count(&self) -> u32 {
        if self.is_none() {
            0
        } else if self.last == NO_OBJECT || self.last < self.first {
            1
        } else {
            u32::from(self.last - self.first) + 1
        }
    }

    /// The object to show `step` animation frames after the state began.
    pub fn at(&self, step: u64) -> Option<u16> {
        let count = u64::from(self.count());
        if count == 0 {
            return None;
        }
        let index = if self.repeat { step % count } else { step.min(count - 1) };
        Some(self.first + index as u16)
    }
}

impl Composition {
    /// Byte offset of the sequence descriptor within the segment body.
    pub(super) const SEQUENCE_AT: usize = 8;

    /// Parses a whole body whose fragments have been joined.
    pub(super) fn parse(body: &[u8]) -> Result<Self, IgError> {
        let mut r = Reader::new(body);
        let width = r.u16()?;
        let height = r.u16()?;
        let frame_rate = r.u8()? >> 4;
        let number = r.u16()?;
        let state = match r.u8()? >> 6 {
            0 => CompositionState::Normal,
            1 => CompositionState::AcquisitionPoint,
            2 => CompositionState::EpochStart,
            _ => CompositionState::EpochContinue,
        };
        let _sequence = r.u8()?;

        let declared = r.u24()? as usize;
        let data = r.rest();
        if declared != data.len() {
            return Err(IgError::Length { declared, actual: data.len() });
        }
        let mut r = Reader::new(data);
        let models = r.u8()?;
        let in_mux = models & 0x80 == 0;
        let ui_model = if models & 0x40 != 0 { UiModel::Popup } else { UiModel::AlwaysOn };
        let (mut composition_timeout, mut selection_timeout) = (None, None);
        if in_mux {
            composition_timeout = Some(r.timestamp()?).filter(|&t| t != 0);
            selection_timeout = Some(r.timestamp()?).filter(|&t| t != 0);
        }
        let user_timeout = r.u24()?;
        let pages = r.list(parse_page)?;
        Ok(Self {
            width,
            height,
            frame_rate,
            number,
            state,
            ui_model,
            composition_timeout,
            selection_timeout,
            user_timeout,
            pages,
        })
    }

    pub fn page(&self, id: u8) -> Option<&Page> {
        self.pages.iter().find(|p| p.id == id)
    }
}

impl Page {
    /// The button with `id` and the index of its overlap group.
    pub fn button(&self, id: u16) -> Option<(usize, &Button)> {
        self.bogs.iter().enumerate().find_map(|(i, bog)| bog.button(id).map(|b| (i, b)))
    }
}

impl Bog {
    pub fn button(&self, id: u16) -> Option<&Button> {
        self.buttons.iter().find(|b| b.id == id)
    }
}

fn parse_page(r: &mut Reader) -> Result<Page, IgError> {
    Ok(Page {
        id: r.u8()?,
        version: r.u8()?,
        uo_mask: UoMask::from_bytes(r.array()?),
        in_effects: parse_effects(r)?,
        out_effects: parse_effects(r)?,
        animation_frame_rate_code: r.u8()?,
        default_selected: r.u16()?,
        default_activated: r.u16()?,
        palette: r.u8()?,
        bogs: r.list(parse_bog)?,
    })
}

fn parse_effects(r: &mut Reader) -> Result<Vec<Effect>, IgError> {
    const WINDOW_LEN: usize = 9;
    r.list(|r| r.take(WINDOW_LEN))?;
    r.list(|r| {
        Ok(Effect {
            duration: r.u24()?,
            palette: r.u8()?,
            objects: r.list(parse_composition_object)?,
        })
    })
}

fn parse_composition_object(r: &mut Reader) -> Result<CompositionObject, IgError> {
    let object = r.u16()?;
    let _window = r.u8()?;
    let cropped = r.u8()? & 0x80 != 0;
    let x = r.u16()?;
    let y = r.u16()?;
    let crop = if cropped {
        let mut next = || r.u16().map(u32::from);
        Some(Rect::new(next()?, next()?, next()?, next()?))
    } else {
        None
    };
    Ok(CompositionObject { object, x, y, crop })
}

fn parse_bog(r: &mut Reader) -> Result<Bog, IgError> {
    Ok(Bog { default_valid: r.u16()?, buttons: r.list(parse_button)? })
}

fn parse_button(r: &mut Reader) -> Result<Button, IgError> {
    let id = r.u16()?;
    let numeric = r.u16()?;
    let auto_action = r.u8()? & 0x80 != 0;
    let (x, y) = (r.u16()?, r.u16()?);
    let (up, down, left, right) = (r.u16()?, r.u16()?, r.u16()?, r.u16()?);
    let normal = parse_frames(r, true)?;
    let selected_sound = r.u8()?;
    let selected = parse_frames(r, true)?;
    let activated_sound = r.u8()?;
    let activated = parse_frames(r, false)?;
    let count = r.u16()?;
    let commands = (0..count)
        .map(|_| Ok(HdmvCommand::parse(&r.array()?)))
        .collect::<Result<_, _>>()?;
    Ok(Button {
        id,
        numeric,
        auto_action,
        x,
        y,
        up,
        down,
        left,
        right,
        normal,
        selected,
        activated,
        selected_sound,
        activated_sound,
        commands,
    })
}

fn parse_frames(r: &mut Reader, can_repeat: bool) -> Result<Frames, IgError> {
    let (first, last) = (r.u16()?, r.u16()?);
    let repeat = can_repeat && r.u8()? & 0x80 != 0;
    Ok(Frames { first, last, repeat })
}

#[cfg(test)]
mod tests {
    use super::Frames;

    #[test]
    fn frames_pick_the_object_for_an_animation_step() {
        let f = |first, last, repeat| Frames { first, last, repeat };
        let cases = [
            ("absent", f(0xffff, 0xffff, false), 0, None),
            ("still", f(7, 7, false), 9, Some(7)),
            ("open-ended range is one frame", f(7, 0xffff, true), 3, Some(7)),
            ("reversed range is one frame", f(7, 3, true), 3, Some(7)),
            ("runs forward", f(7, 9, false), 1, Some(8)),
            ("holds the last frame", f(7, 9, false), 50, Some(9)),
            ("loops", f(7, 9, true), 4, Some(8)),
        ];
        for (name, frames, step, want) in cases {
            assert_eq!(frames.at(step), want, "{name}");
        }
    }
}
