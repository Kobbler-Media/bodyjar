//! `HRangeLook`: a framed track with a filled thumb.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component;
use crate::gui::focus::opt_ref;
use crate::natutil::{fget_i32, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Ret};

use super::fields::{boxed, is_a};
use super::orient::Axis;
use super::range::STATIC;
use super::{draw, look};

pub const LOOK: &str = "org/havi/ui/HRangeLook";
/// The descriptor of `HAdjustableLook.hitTest`.
pub const HIT_TEST: &str = "(Lorg/havi/ui/HOrientable;Ljava/awt/Point;)I";
/// The descriptor of `HAdjustableLook.getValue`.
pub const GET_VALUE: &str = "(Lorg/havi/ui/HOrientable;Ljava/awt/Point;)Ljava/lang/Integer;";
/// `HAdjustableLook.ADJUST_NONE`.
pub const NONE: i32 = -1;
const PAGE_LESS: i32 = -4;
const PAGE_MORE: i32 = -5;
const THUMB: i32 = -6;
const FRAME: i32 = 1;
const SHORTEST_THUMB: i32 = 4;

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(LOOK, "java/lang/Object")
    .implements(&["org/havi/ui/HExtendedLook", "org/havi/ui/HAdjustableLook"])
    .with(&[&look::BASE])
    .methods(&[
        m("fillBackground", look::DRAW, look::fill_all),
        m("renderVisible", look::DRAW, render),
        m("hitTest", HIT_TEST, |a, c, _| {
            let hit = match (Track::read(a, c)?, point(a, c)?) {
                (Some(t), Some(p)) => t.hit(p),
                _ => NONE,
            };
            Ok(Some(Value::Int(hit)))
        }),
        m("getValue", GET_VALUE, |a, c, _| {
            let value = match (Track::read(a, c)?, point(a, c)?) {
                (Some(t), Some(p)) => t.value_at(p),
                _ => None,
            };
            match value {
                Some(v) => Ok(Some(Value::Ref(boxed(c, v)?))),
                None => Ok(opt_ref(None)),
            }
        }),
    ])];

pub fn point(a: &[Value], c: &mut NativeCtx<'_>) -> Result<Option<(i32, i32)>, JavaFault> {
    let p = ref_arg(a, 2);
    if p.is_null() {
        return Ok(None);
    }
    Ok(Some((fget_i32(c.machine(), p, "x")?, fget_i32(c.machine(), p, "y")?)))
}

struct Track {
    area: [i32; 4],
    axis: Axis,
    min: i32,
    max: i32,
    value: i32,
    before: i32,
    after: i32,
}

impl Track {
    /// The track of the widget in the first argument.
    fn read(a: &[Value], c: &mut NativeCtx<'_>) -> Result<Option<Track>, JavaFault> {
        Track::of(c, recv(a, "HRangeLook")?, ref_arg(a, 1))
    }

    fn of(c: &mut NativeCtx<'_>, look: JRef, v: JRef) -> Result<Option<Track>, JavaFault> {
        if !is_a(c, v, STATIC)? {
            return Ok(None);
        }
        let Some(area) = look::content_area(c, look, v)? else { return Ok(None) };
        let axis = Axis::of(c, v)?;
        let mut get = |name| fget_i32(c.machine(), v, name);
        Ok(Some(Track {
            area,
            axis,
            min: get("minimum")?,
            max: get("maximum")?,
            value: get("value")?,
            before: get("thumbMin")?,
            after: get("thumbMax")?,
        }))
    }

    /// Start and length of the thumb along the axis.
    fn thumb(&self) -> (i32, i32) {
        let len = i64::from(self.axis.length(self.area));
        let span = (i64::from(self.max) - i64::from(self.min)).max(1);
        let at = |v: i64| ((v - i64::from(self.min)) * len / span).clamp(0, len);
        let value = i64::from(self.value);
        let from = at(value - i64::from(self.before));
        let to = at(value + i64::from(self.after));
        let shortest = i64::from(SHORTEST_THUMB).min(len);
        if to - from >= shortest {
            return (from as i32, (to - from) as i32);
        }
        let from = ((from + to - shortest) / 2).clamp(0, len - shortest);
        (from as i32, shortest as i32)
    }

    fn hit(&self, p: (i32, i32)) -> i32 {
        let (from, len) = self.thumb();
        match self.axis.position(self.area, p) {
            None => NONE,
            Some(at) if at < from => PAGE_LESS,
            Some(at) if at < from + len => THUMB,
            Some(_) => PAGE_MORE,
        }
    }

    fn value_at(&self, p: (i32, i32)) -> Option<i32> {
        let at = i64::from(self.axis.position(self.area, p)?);
        let last = i64::from(self.axis.length(self.area) - 1).max(1);
        let span = i64::from(self.max) - i64::from(self.min);
        Some((i64::from(self.min) + (at * span + last / 2) / last) as i32)
    }
}

fn render(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, g, v) = (recv(a, "HRangeLook.renderVisible")?, ref_arg(a, 1), ref_arg(a, 2));
    if let Some(track) = Track::of(c, this, v)? {
        let fg = component::inherited_attr(c.machine(), v, "foreground")?;
        let (from, len) = track.thumb();
        draw::set_color(c, g, fg)?;
        draw::frame(c, g, track.area, FRAME)?;
        draw::fill(c, g, track.axis.segment(track.area, from, len))?;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(orientation: i32, value: i32, offsets: i32) -> Track {
        Track {
            area: [0, 0, 101, 101],
            axis: Axis(orientation),
            min: 0,
            max: 100,
            value,
            before: offsets,
            after: offsets,
        }
    }

    #[test]
    fn the_thumb_covers_its_offsets_and_stays_on_the_track() {
        for (value, offsets, want) in [
            (0, 0, (0, 4)),
            (50, 0, (48, 4)),
            (100, 0, (97, 4)),
            (50, 10, (40, 20)),
            (0, 10, (0, 10)),
            (100, 10, (90, 11)),
        ] {
            assert_eq!(track(0, value, offsets).thumb(), want, "{value} {offsets}");
        }
    }

    #[test]
    fn points_map_to_parts_and_values() {
        for (orientation, p, hit, value) in [
            (0, (20, 5), PAGE_LESS, Some(20)),
            (0, (50, 5), THUMB, Some(50)),
            (0, (100, 5), PAGE_MORE, Some(100)),
            (1, (100, 5), PAGE_LESS, Some(0)),
            (2, (5, 80), PAGE_MORE, Some(80)),
            (0, (101, 5), NONE, None),
        ] {
            let t = track(orientation, 50, 10);
            assert_eq!((t.hit(p), t.value_at(p)), (hit, value), "{orientation} {p:?}");
        }
    }
}
