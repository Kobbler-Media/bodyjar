//! `HOrientable`: the axis a list, slider or scroll bar runs along.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::JavaFault;

use crate::awt::component::int_field;
use crate::natutil::{fget_i32, int_arg, recv};
use crate::table::{field, m, Mixin};

use super::fields::set_int;
use super::navigate::{DOWN, LEFT, RIGHT, UP};
use super::visible::{changed_int, hint, one_of};

pub const TOP_TO_BOTTOM: i32 = 2;

pub static ORIENTABLE: Mixin = Mixin {
    fields: &[field("orientation", "I")],
    methods: &[
        m("getOrientation", "()I", |a, c, _| int_field(a, c, "orientation")),
        m("setOrientation", "(I)V", |a, c, _| {
            one_of(int_arg(a, 1), &[0, 1, 2, 3], "orientation")?;
            let this = recv(a, "setOrientation")?;
            let old = fget_i32(c.machine(), this, "orientation")?;
            set_int(a, c, "orientation")?;
            changed_int(c, this, hint::ORIENTATION, old)?;
            Ok(None)
        }),
    ],
};

#[derive(Clone, Copy, Debug)]
pub struct Axis(pub i32);

impl Axis {
    pub fn of(c: &mut NativeCtx<'_>, v: JRef) -> Result<Axis, JavaFault> {
        let o = c.call_method(v, "getOrientation", "()I", &[])?;
        Ok(Axis(int_arg(&[o], 0)))
    }

    pub fn horizontal(self) -> bool {
        self.0 < TOP_TO_BOTTOM
    }

    fn reversed(self) -> bool {
        self.0 & 1 != 0
    }

    /// The arrow keys towards the start and the end.
    pub fn keys(self) -> (i32, i32) {
        let (first, last) = if self.horizontal() { (LEFT, RIGHT) } else { (UP, DOWN) };
        if self.reversed() { (last, first) } else { (first, last) }
    }

    pub fn length(self, area: [i32; 4]) -> i32 {
        if self.horizontal() { area[2] } else { area[3] }
    }

    /// The part of an area from `at`, `len` long, counted from the start of the axis.
    pub fn segment(self, [x, y, w, h]: [i32; 4], at: i32, len: i32) -> [i32; 4] {
        let at = if self.reversed() { self.length([x, y, w, h]) - at - len } else { at };
        if self.horizontal() { [x + at, y, len, h] } else { [x, y + at, w, len] }
    }

    /// How far along the axis a point lies; `None` outside the area.
    pub fn position(self, [x, y, w, h]: [i32; 4], (px, py): (i32, i32)) -> Option<i32> {
        if px < x || py < y || px >= x + w || py >= y + h {
            return None;
        }
        let at = if self.horizontal() { px - x } else { py - y };
        Some(if self.reversed() { self.length([x, y, w, h]) - 1 - at } else { at })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_and_positions_follow_the_orientation() {
        const AREA: [i32; 4] = [10, 20, 100, 50];
        for (orientation, keys, segment, position) in [
            (0, (LEFT, RIGHT), [15, 20, 8, 50], Some(5)),
            (1, (RIGHT, LEFT), [97, 20, 8, 50], Some(94)),
            (2, (UP, DOWN), [10, 25, 100, 8], Some(1)),
            (3, (DOWN, UP), [10, 57, 100, 8], Some(48)),
        ] {
            let axis = Axis(orientation);
            assert_eq!(axis.keys(), keys, "{orientation}");
            assert_eq!(axis.segment(AREA, 5, 8), segment, "{orientation}");
            assert_eq!(axis.position(AREA, (15, 21)), position, "{orientation}");
            assert_eq!(axis.position(AREA, (110, 21)), None, "{orientation}");
        }
    }
}
