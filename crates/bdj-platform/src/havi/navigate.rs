//! Shared behaviour of `HNavigable`, `HActionable` and `HSwitchable` widgets.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::ref_field;
use crate::awt::event::{self, fire, ACTION_PERFORMED, FOCUS_GAINED, FOCUS_LOST, KEY_PRESSED};
use crate::awt::list;
use crate::gui::{focus, queue};
use crate::natutil::{fget_bool, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, m, prot, Mixin, Ret};

use super::event::{new_action_event, FOCUS_TRANSFER};
use super::fields::{listen, notify, set_ref, unlisten};
use super::{entry, list as group, range, sound, toggle, visible};

pub const ENTER: i32 = 10;
pub const LEFT: i32 = 37;
pub const UP: i32 = 38;
pub const RIGHT: i32 = 39;
pub const DOWN: i32 = 40;

const FOCUS_LISTENER: &str = "(Lorg/havi/ui/event/HFocusListener;)V";
const ACTION_LISTENER: &str = "(Lorg/havi/ui/event/HActionListener;)V";
const GET_SOUND: &str = "()Lorg/havi/ui/HSound;";
const SET_SOUND: &str = "(Lorg/havi/ui/HSound;)V";
const FOCUS_DESC: &str = "(Ljava/awt/event/FocusEvent;)V";

/// Where the focus goes from a widget, and who hears about it.
pub static NAVIGABLE: Mixin = Mixin {
    fields: &[
        field("moveKeys", "[I"),
        field("moveTargets", "[Ljava/lang/Object;"),
        field("gainSound", sound::DESC),
        field("loseSound", sound::DESC),
        field("hFocusListeners", "[Ljava/lang/Object;"),
    ],
    methods: &[
        m("setMove", "(ILorg/havi/ui/HNavigable;)V", |a, c, _| {
            set_moves(c.machine(), recv(a, "setMove")?, &[(int_arg(a, 1), ref_arg(a, 2))])?;
            Ok(None)
        }),
        m("getMove", "(I)Lorg/havi/ui/HNavigable;", |a, c, _| {
            Ok(focus::opt_ref(target(c.machine(), recv(a, "getMove")?, int_arg(a, 1))?))
        }),
        m("setFocusTraversal", "(Lorg/havi/ui/HNavigable;Lorg/havi/ui/HNavigable;Lorg/havi/ui/HNavigable;Lorg/havi/ui/HNavigable;)V", |a, c, _| {
            let moves = [(UP, 1), (DOWN, 2), (LEFT, 3), (RIGHT, 4)].map(|(k, i)| (k, ref_arg(a, i)));
            set_moves(c.machine(), recv(a, "setFocusTraversal")?, &moves)?;
            Ok(None)
        }),
        m("isSelected", "()Z", |a, _, s| {
            Ok(Some(Value::Int(focus::has_focus(s, recv(a, "isSelected")?) as i32)))
        }),
        m("setGainFocusSound", SET_SOUND, |a, c, _| set_ref(a, c, "gainSound", sound::DESC)),
        m("setLoseFocusSound", SET_SOUND, |a, c, _| set_ref(a, c, "loseSound", sound::DESC)),
        m("getGainFocusSound", GET_SOUND, |a, c, _| ref_field(a, c, "gainSound")),
        m("getLoseFocusSound", GET_SOUND, |a, c, _| ref_field(a, c, "loseSound")),
        m("addHFocusListener", FOCUS_LISTENER, |a, c, _| listen(a, c, "hFocusListeners")),
        m("removeHFocusListener", FOCUS_LISTENER, |a, c, _| unlisten(a, c, "hFocusListeners")),
        m("getNavigationKeys", "()[I", |a, c, _| {
            let keys: Vec<i32> =
                moves(c.machine(), recv(a, "getNavigationKeys")?)?.iter().map(|m| m.0).collect();
            if keys.is_empty() {
                return Ok(focus::opt_ref(None));
            }
            Ok(Some(Value::Ref(list::new_int_array(c.machine(), &keys)?)))
        }),
    ],
};

/// Event handling of a widget that only navigates.
pub static NAVIGATION_EVENTS: Mixin = Mixin {
    fields: &[],
    methods: &[
        m("processHFocusEvent", "(Lorg/havi/ui/event/HFocusEvent;)V", |a, c, _| {
            focus_changed(c, recv(a, "processHFocusEvent")?, ref_arg(a, 1))?;
            Ok(None)
        }),
        prot("processKeyEvent", "(Ljava/awt/event/KeyEvent;)V", process_key),
    ],
};

/// `HActionable` on top of an inherited `HNavigable`.
pub static ACTIONABLE: Mixin = Mixin {
    fields: &[
        field("hActionListeners", "[Ljava/lang/Object;"),
        field("actionCommand", "Ljava/lang/String;"),
        field("actionSound", sound::DESC),
    ],
    methods: &[
        m("addHActionListener", ACTION_LISTENER, |a, c, _| listen(a, c, "hActionListeners")),
        m("removeHActionListener", ACTION_LISTENER, |a, c, _| unlisten(a, c, "hActionListeners")),
        m("setActionCommand", "(Ljava/lang/String;)V", |a, c, _| {
            set_ref(a, c, "actionCommand", "Ljava/lang/String;")
        }),
        m("getActionCommand", "()Ljava/lang/String;", |a, c, _| ref_field(a, c, "actionCommand")),
        m("setActionSound", SET_SOUND, |a, c, _| set_ref(a, c, "actionSound", sound::DESC)),
        m("getActionSound", GET_SOUND, |a, c, _| ref_field(a, c, "actionSound")),
        m("processHActionEvent", "(Lorg/havi/ui/event/HActionEvent;)V", |a, c, _| {
            let (this, e) = (recv(a, "processHActionEvent")?, ref_arg(a, 1));
            visible::change_state(c, this, visible::ACTIONED, 0)?;
            announce_action(c, this, e, "actionSound")?;
            visible::change_state(c, this, 0, visible::ACTIONED)?;
            Ok(None)
        }),
        prot("processKeyEvent", "(Ljava/awt/event/KeyEvent;)V", |a, c, s| {
            let (this, e) = (recv(a, "processKeyEvent")?, ref_arg(a, 1));
            if pressed(c.machine(), e)? != Some(ENTER) {
                return process_key(a, c, s);
            }
            consume(c.machine(), e)?;
            if visible::state(c, this)? & visible::DISABLED != 0 {
                return Ok(None);
            }
            let command = c.call_method(this, "getActionCommand", "()Ljava/lang/String;", &[])?;
            let command = ref_arg(&[command], 0);
            let action = new_action_event(c, this, command)?;
            let desc = "(Lorg/havi/ui/event/HActionEvent;)V";
            queue::call_void(c.machine(), this, "processHActionEvent", desc, &[Value::Ref(action)])?;
            Ok(None)
        }),
    ],
};

/// `HSwitchable` on top of an inherited `HActionable`.
pub static SWITCHABLE: Mixin = Mixin {
    fields: &[field("unsetSound", sound::DESC)],
    methods: &[
        m("getSwitchableState", "()Z", |a, c, _| {
            let on = visible::state(c, recv(a, "getSwitchableState")?)? & visible::ACTIONED != 0;
            Ok(Some(Value::Int(on as i32)))
        }),
        m("setSwitchableState", "(Z)V", |a, c, _| {
            toggle::switch(c, recv(a, "setSwitchableState")?, int_arg(a, 1) != 0)?;
            Ok(None)
        }),
        m("setUnsetActionSound", SET_SOUND, |a, c, _| set_ref(a, c, "unsetSound", sound::DESC)),
        m("getUnsetActionSound", GET_SOUND, |a, c, _| ref_field(a, c, "unsetSound")),
        m("processHActionEvent", "(Lorg/havi/ui/event/HActionEvent;)V", |a, c, _| {
            let (this, e) = (recv(a, "processHActionEvent")?, ref_arg(a, 1));
            let on = visible::state(c, this)? & visible::ACTIONED == 0;
            queue::call_void(c.machine(), this, "setSwitchableState", "(Z)V", &[Value::Int(on as i32)])?;
            announce_action(c, this, e, if on { "actionSound" } else { "unsetSound" })?;
            Ok(None)
        }),
    ],
};

fn announce_action(
    c: &mut NativeCtx<'_>,
    this: JRef,
    e: JRef,
    sound_field: &str,
) -> Result<(), JavaFault> {
    if e.is_null() || fget_i32(c.machine(), e, "id")? != ACTION_PERFORMED {
        return Ok(());
    }
    let sound = fget_ref(c.machine(), this, sound_field)?;
    sound::play(c, sound)?;
    let desc = "(Ljava/awt/event/ActionEvent;)V";
    notify(c, this, "hActionListeners", ("actionPerformed", desc), e)
}

fn moves(machine: &mut Machine, this: JRef) -> Result<Vec<(i32, JRef)>, JavaFault> {
    let targets = list::items(machine, this, "moveTargets");
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let keys = fget_ref(machine, this, "moveKeys")?;
    let keys = list::read_ints(machine, keys, 0, targets.len() as i32)?;
    Ok(keys.into_iter().zip(targets).collect())
}

fn set_moves(machine: &mut Machine, this: JRef, new: &[(i32, JRef)]) -> Result<(), JavaFault> {
    let mut all = moves(machine, this)?;
    for (key, to) in new {
        all.retain(|m| m.0 != *key);
        if !to.is_null() {
            all.push((*key, *to));
        }
    }
    let (keys, targets): (Vec<i32>, Vec<JRef>) = all.into_iter().unzip();
    let keys = list::new_int_array(machine, &keys)?;
    fset(machine, this, "moveKeys", "[I", Value::Ref(keys))?;
    list::set(machine, this, "moveTargets", &targets)
}

fn target(machine: &mut Machine, this: JRef, key: i32) -> Result<Option<JRef>, JavaFault> {
    Ok(moves(machine, this)?.into_iter().find(|m| m.0 == key).map(|m| m.1))
}

/// Move the focus the way `key` leads, if it leads anywhere.
fn follow(c: &mut NativeCtx<'_>, this: JRef, key: i32) -> Result<bool, JavaFault> {
    let desc = "(I)Lorg/havi/ui/HNavigable;";
    let to = ref_arg(&[c.call_method(this, "getMove", desc, &[Value::Int(key)])?], 0);
    if !super::fields::is_a(c, to, "java/awt/Component")? {
        return Ok(false);
    }
    queue::call_void(c.machine(), to, "requestFocus", "()V", &[])?;
    Ok(true)
}

/// The key code of an unconsumed `KEY_PRESSED` event.
pub fn pressed(machine: &mut Machine, e: JRef) -> Result<Option<i32>, JavaFault> {
    if e.is_null() || fget_i32(machine, e, "id")? != KEY_PRESSED || event::is_consumed(machine, e) {
        return Ok(None);
    }
    fget_i32(machine, e, "keyCode").map(Some)
}

pub fn consume(machine: &mut Machine, e: JRef) -> Result<(), JavaFault> {
    fset(machine, e, "consumed", "Z", Value::Int(1))
}

/// Navigate on arrow keys; anything else goes to the key listeners.
pub fn process_key(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, e) = (recv(a, "processKeyEvent")?, ref_arg(a, 1));
    if let Some(key) = pressed(c.machine(), e)? {
        if follow(c, this, key)? {
            consume(c.machine(), e)?;
            return Ok(None);
        }
    }
    fire(a, c, "keyListeners", event::KEYS)
}

pub fn focus_changed(c: &mut NativeCtx<'_>, this: JRef, e: JRef) -> Result<(), JavaFault> {
    let (set, clear, sound, method) = match fget_i32(c.machine(), e, "id")? {
        FOCUS_GAINED => (visible::FOCUSED, 0, "gainSound", "focusGained"),
        FOCUS_LOST => (0, visible::FOCUSED, "loseSound", "focusLost"),
        FOCUS_TRANSFER => {
            let key = fget_i32(c.machine(), e, "transfer")?;
            return follow(c, this, key).map(|_| ());
        }
        _ => return Ok(()),
    };
    visible::change_state(c, this, set, clear)?;
    if method == "focusLost" {
        let gained = fget_ref(c.machine(), this, "gainSound")?;
        sound::stop(c, gained)?;
    }
    let sound = fget_ref(c.machine(), this, sound)?;
    sound::play(c, sound)?;
    notify(c, this, "hFocusListeners", (method, FOCUS_DESC), e)
}

/// End whatever mode a widget is in: choosing, adjusting or editing.
pub fn leave_mode(c: &mut NativeCtx<'_>, this: JRef) -> Result<(), JavaFault> {
    if super::fields::is_a(c, this, group::GROUP)? {
        group::leave(c, this)
    } else if super::fields::is_a(c, this, range::VALUE)? {
        range::leave(c, this)
    } else if super::fields::is_a(c, this, entry::ENTRY)? {
        entry::leave(c, this)
    } else {
        Ok(())
    }
}

pub fn is_on(c: &mut NativeCtx<'_>, this: JRef, name: &str) -> Result<bool, JavaFault> {
    Ok(fget_bool(c.machine(), this, name)? != 0)
}