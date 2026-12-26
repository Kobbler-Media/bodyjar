//! `HStaticRange`, `HRange` and `HRangeValue`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{bool_field, int_field, ref_field};
use crate::awt::event::FOCUS_LOST;
use crate::gui::queue;
use crate::natutil::{fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, int, m, prot, ClassDef, Mixin, Ret};

use super::component::bounds_arg;
use super::event::{new_event, ADJUST};
use super::fields::{bad_argument, listen, notify, set_int, set_ref, unlisten};
use super::look::look_accessors;
use super::navigate::{
    consume, focus_changed, is_on, pressed, process_key, ENTER, NAVIGABLE, NAVIGATION_EVENTS,
};
use super::orient::{Axis, ORIENTABLE};
use super::visible::{self, hint};
use super::{look, rangelook, sound};

pub const STATIC: &str = "org/havi/ui/HStaticRange";
const RANGE: &str = "org/havi/ui/HRange";
pub const VALUE: &str = "org/havi/ui/HRangeValue";
const SCROLLBAR: i32 = 1;
const LISTENER: &str = "(Lorg/havi/ui/event/HAdjustmentListener;)V";
const EVENT: &str = "(Lorg/havi/ui/event/HAdjustmentEvent;)V";
pub const PAGE_UP: i32 = 33;
pub const PAGE_DOWN: i32 = 34;

const LESS: i32 = ADJUST + 1;
const MORE: i32 = ADJUST + 2;
const PAGE_LESS: i32 = ADJUST + 3;
const PAGE_MORE: i32 = ADJUST + 4;
const END: i32 = ADJUST + 5;

static STATIC_LOOK: Mixin = look_accessors!(STATIC, "org/havi/ui/HRangeLook");
static RANGE_LOOK: Mixin = look_accessors!(RANGE, "org/havi/ui/HRangeLook");
static VALUE_LOOK: Mixin = look_accessors!(VALUE, "org/havi/ui/HRangeLook");

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::class(STATIC, visible::VISIBLE)
        .implements(&["org/havi/ui/HNoInputPreferred", "org/havi/ui/HOrientable"])
        .with(&[&STATIC_LOOK, &ORIENTABLE])
        .fields(&[
            int("SLIDER_BEHAVIOR", 0),
            int("SCROLLBAR_BEHAVIOR", SCROLLBAR),
            field("minimum", "I"),
            field("maximum", "I"),
            field("value", "I"),
            field("behavior", "I"),
            field("thumbMin", "I"),
            field("thumbMax", "I"),
        ])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, STATIC)),
            m("<init>", "(IIII)V", |a, c, s| init(a, c, s, STATIC)),
            m("<init>", "(IIIIIIII)V", |a, c, s| init(a, c, s, STATIC)),
            m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| visible::set_look(a, c, s, rangelook::LOOK)),
            m("setRange", "(II)Z", |a, c, _| {
                let this = recv(a, "HStaticRange.setRange")?;
                let (min, max) = (int_arg(a, 1), int_arg(a, 2));
                if min >= max {
                    return Ok(Some(Value::Int(0)));
                }
                fset(c.machine(), this, "minimum", "I", Value::Int(min))?;
                fset(c.machine(), this, "maximum", "I", Value::Int(max))?;
                visible::changed_int(c, this, hint::MIN_MAX, 0)?;
                keep_in_range(c, this)?;
                Ok(Some(Value::Int(1)))
            }),
            m("getMinValue", "()I", |a, c, _| int_field(a, c, "minimum")),
            m("getMaxValue", "()I", |a, c, _| int_field(a, c, "maximum")),
            m("setValue", "(I)V", |a, c, _| {
                set_value(c, recv(a, "HStaticRange.setValue")?, int_arg(a, 1))?;
                Ok(None)
            }),
            m("getValue", "()I", |a, c, _| int_field(a, c, "value")),
            m("setThumbOffsets", "(II)V", |a, c, _| {
                let this = recv(a, "HStaticRange.setThumbOffsets")?;
                let (before, after) = (int_arg(a, 1), int_arg(a, 2));
                if before < 0 || after < 0 {
                    return Err(bad_argument(format!("thumb offsets {before}, {after}")));
                }
                fset(c.machine(), this, "thumbMin", "I", Value::Int(before))?;
                fset(c.machine(), this, "thumbMax", "I", Value::Int(after))?;
                visible::changed_int(c, this, hint::THUMB, 0)?;
                keep_in_range(c, this)?;
                Ok(None)
            }),
            m("getThumbMinOffset", "()I", |a, c, _| int_field(a, c, "thumbMin")),
            m("getThumbMaxOffset", "()I", |a, c, _| int_field(a, c, "thumbMax")),
            m("setBehavior", "(I)V", |a, c, _| {
                visible::one_of(int_arg(a, 1), &[0, SCROLLBAR], "behavior")?;
                set_int(a, c, "behavior")?;
                keep_in_range(c, recv(a, "HStaticRange.setBehavior")?)?;
                Ok(None)
            }),
            m("getBehavior", "()I", |a, c, _| int_field(a, c, "behavior")),
        ]),
    ClassDef::class(RANGE, STATIC)
        .implements(&["org/havi/ui/HNavigable"])
        .with(&[&RANGE_LOOK, &NAVIGABLE, &NAVIGATION_EVENTS])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, RANGE)),
            m("<init>", "(IIII)V", |a, c, s| init(a, c, s, RANGE)),
            m("<init>", "(IIIIIIII)V", |a, c, s| init(a, c, s, RANGE)),
        ]),
    ClassDef::class(VALUE, RANGE)
        .implements(&["org/havi/ui/HAdjustmentValue"])
        .with(&[&VALUE_LOOK])
        .fields(&[
            field("unitIncrement", "I"),
            field("blockIncrement", "I"),
            field("adjustMode", "Z"),
            field("adjustmentListeners", "[Ljava/lang/Object;"),
            field("adjustmentSound", sound::DESC),
        ])
        .methods(&[
            m("<init>", "()V", init_adjustable),
            m("<init>", "(IIII)V", init_adjustable),
            m("<init>", "(IIIIIIII)V", init_adjustable),
            m("setUnitIncrement", "(I)V", |a, c, _| set_increment(a, c, "unitIncrement")),
            m("getUnitIncrement", "()I", |a, c, _| int_field(a, c, "unitIncrement")),
            m("setBlockIncrement", "(I)V", |a, c, _| set_increment(a, c, "blockIncrement")),
            m("getBlockIncrement", "()I", |a, c, _| int_field(a, c, "blockIncrement")),
            m("addAdjustmentListener", LISTENER, |a, c, _| listen(a, c, "adjustmentListeners")),
            m("removeAdjustmentListener", LISTENER, |a, c, _| unlisten(a, c, "adjustmentListeners")),
            m("setAdjustmentSound", "(Lorg/havi/ui/HSound;)V", |a, c, _| {
                set_ref(a, c, "adjustmentSound", sound::DESC)
            }),
            m("getAdjustmentSound", "()Lorg/havi/ui/HSound;", |a, c, _| ref_field(a, c, "adjustmentSound")),
            m("getAdjustMode", "()Z", |a, c, _| bool_field(a, c, "adjustMode")),
            m("setAdjustMode", "(Z)V", |a, c, _| {
                set_mode(c, recv(a, "HRangeValue.setAdjustMode")?, int_arg(a, 1) != 0)?;
                Ok(None)
            }),
            m("processHAdjustmentEvent", EVENT, adjust),
            m("processHFocusEvent", "(Lorg/havi/ui/event/HFocusEvent;)V", |a, c, _| {
                let (this, e) = (recv(a, "HRangeValue.processHFocusEvent")?, ref_arg(a, 1));
                if fget_i32(c.machine(), e, "id")? == FOCUS_LOST {
                    leave(c, this)?;
                }
                focus_changed(c, this, e)?;
                Ok(None)
            }),
            prot("processKeyEvent", "(Ljava/awt/event/KeyEvent;)V", key),
        ]),
];

/// Constructor arguments: orientation, minimum, maximum, value, then the bounds.
fn init(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, class: &'static str) -> Ret {
    let this = recv(a, "HStaticRange.<init>")?;
    let look = look::default_look(c, s, class, rangelook::LOOK)?;
    visible::init(c, this, look, if a.len() > 5 { bounds_arg(a, 5) } else { [0; 4] })?;
    let given = a.len() > 4;
    let orientation = int_arg(a, 1);
    visible::one_of(orientation, &[0, 1, 2, 3], "orientation")?;
    let (min, max) = if given && int_arg(a, 2) < int_arg(a, 3) {
        (int_arg(a, 2), int_arg(a, 3))
    } else {
        (0, 100)
    };
    for (name, v) in [
        ("orientation", orientation),
        ("minimum", min),
        ("maximum", max),
        ("value", int_arg(a, 4).clamp(min, max)),
        ("halign", 1),
        ("valign", 4),
    ] {
        fset(c.machine(), this, name, "I", Value::Int(v))?;
    }
    Ok(None)
}

fn init_adjustable(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "HRangeValue.<init>")?;
    for name in ["unitIncrement", "blockIncrement"] {
        fset(c.machine(), this, name, "I", Value::Int(1))?;
    }
    init(a, c, s, VALUE)
}

fn set_increment(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    fset(c.machine(), recv(a, name)?, name, "I", Value::Int(int_arg(a, 1).max(1)))?;
    Ok(None)
}

fn set_value(c: &mut NativeCtx<'_>, this: JRef, v: i32) -> Result<(), JavaFault> {
    let mut get = |name| fget_i32(c.machine(), this, name);
    let (mut min, mut max) = (get("minimum")?, get("maximum")?);
    if get("behavior")? == SCROLLBAR {
        min = min.saturating_add(get("thumbMin")?);
        max = max.saturating_sub(get("thumbMax")?).max(min);
    }
    let (old, new) = (get("value")?, v.clamp(min, max));
    if old == new {
        return Ok(());
    }
    fset(c.machine(), this, "value", "I", Value::Int(new))?;
    visible::changed_int(c, this, hint::ADJUSTMENT, old)
}

fn keep_in_range(c: &mut NativeCtx<'_>, this: JRef) -> Result<(), JavaFault> {
    let v = fget_i32(c.machine(), this, "value")?;
    set_value(c, this, v)
}

fn set_mode(c: &mut NativeCtx<'_>, this: JRef, on: bool) -> Result<(), JavaFault> {
    fset(c.machine(), this, "adjustMode", "Z", Value::Int(on as i32))?;
    visible::changed_int(c, this, hint::UNKNOWN, 0)
}

/// End the mode ENTER starts, if it is on.
pub fn leave(c: &mut NativeCtx<'_>, this: JRef) -> Result<(), JavaFault> {
    if is_on(c, this, "adjustMode")? { send(c, this, END) } else { Ok(()) }
}

fn send(c: &mut NativeCtx<'_>, this: JRef, id: i32) -> Result<(), JavaFault> {
    let e = new_event(c, "org/havi/ui/event/HAdjustmentEvent", this, id)?;
    queue::call_void(c.machine(), this, "processHAdjustmentEvent", EVENT, &[Value::Ref(e)])
}

fn adjust(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, e) = (recv(a, "processHAdjustmentEvent")?, ref_arg(a, 1));
    let id = fget_i32(c.machine(), e, "id")?;
    let step = match id {
        ADJUST | END => {
            set_mode(c, this, id == ADJUST)?;
            None
        }
        LESS | MORE => Some("unitIncrement"),
        PAGE_LESS | PAGE_MORE => Some("blockIncrement"),
        _ => return Ok(None),
    };
    if let Some(step) = step {
        let by = fget_i32(c.machine(), this, step)?;
        let by = if matches!(id, LESS | PAGE_LESS) { -by } else { by };
        let old = fget_i32(c.machine(), this, "value")?;
        queue::call_void(c.machine(), this, "setValue", "(I)V", &[Value::Int(old.saturating_add(by))])?;
        let sound = fget_ref(c.machine(), this, "adjustmentSound")?;
        sound::play(c, sound)?;
    }
    notify(c, this, "adjustmentListeners", ("valueChanged", EVENT), e)?;
    Ok(None)
}

fn key(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, e) = (recv(a, "HRangeValue.processKeyEvent")?, ref_arg(a, 1));
    let Some(key) = pressed(c.machine(), e)? else { return process_key(a, c, s) };
    let adjusting = is_on(c, this, "adjustMode")?;
    let (less, more) = Axis::of(c, this)?.keys();
    let id = match (key, adjusting) {
        (ENTER, false) => ADJUST,
        (ENTER, true) => END,
        (PAGE_UP, true) => PAGE_LESS,
        (PAGE_DOWN, true) => PAGE_MORE,
        (k, true) if k == less => LESS,
        (k, true) if k == more => MORE,
        _ => return process_key(a, c, s),
    };
    if visible::state(c, this)? & visible::DISABLED == 0 {
        send(c, this, id)?;
    }
    consume(c.machine(), e)?;
    Ok(None)
}
