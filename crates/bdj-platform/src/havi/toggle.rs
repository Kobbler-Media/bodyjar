//! `HToggleGroup` and the switching of `HToggleButton`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{bool_field, ref_field};
use crate::awt::list;
use crate::gui::queue;
use crate::natutil::{fget_ref, fset, int_arg, recv, ref_arg};
use crate::table::{field, m, prot, ClassDef, Mixin, Ret};

use super::fields::bad_argument;
use super::navigate::is_on;
use super::visible::{self, ACTIONED, DISABLED};

const BUTTON: &str = "Lorg/havi/ui/HToggleButton;";
const GROUP_DESC: &str = "Lorg/havi/ui/HToggleGroup;";

pub const GROUP: ClassDef = ClassDef::class("org/havi/ui/HToggleGroup", "java/lang/Object")
    .fields(&[
        field("buttons", "[Ljava/lang/Object;"),
        field("current", BUTTON),
        field("forced", "Z"),
        field("enabled", "Z"),
    ])
    .methods(&[
        m("<init>", "()V", |a, c, _| {
            fset(c.machine(), recv(a, "HToggleGroup.<init>")?, "enabled", "Z", Value::Int(1))?;
            Ok(None)
        }),
        m("getCurrent", "()Lorg/havi/ui/HToggleButton;", |a, c, _| ref_field(a, c, "current")),
        m("setCurrent", "(Lorg/havi/ui/HToggleButton;)V", |a, c, _| {
            let (this, button) = (recv(a, "HToggleGroup.setCurrent")?, ref_arg(a, 1));
            let current = fget_ref(c.machine(), this, "current")?;
            if button.is_null() {
                if !current.is_null() {
                    switch(c, current, false)?;
                }
            } else if list::items(c.machine(), this, "buttons").contains(&button) {
                switch(c, button, true)?;
            }
            Ok(None)
        }),
        m("setForcedSelection", "(Z)V", |a, c, _| {
            let this = recv(a, "HToggleGroup.setForcedSelection")?;
            fset(c.machine(), this, "forced", "Z", Value::Int((int_arg(a, 1) != 0) as i32))?;
            enforce(c, this)?;
            Ok(None)
        }),
        m("getForcedSelection", "()Z", |a, c, _| bool_field(a, c, "forced")),
        m("setEnabled", "(Z)V", |a, c, _| {
            let this = recv(a, "HToggleGroup.setEnabled")?;
            let on = int_arg(a, 1) != 0;
            fset(c.machine(), this, "enabled", "Z", Value::Int(on as i32))?;
            for b in list::items(c.machine(), this, "buttons") {
                enable(c, b, on)?;
            }
            Ok(None)
        }),
        m("isEnabled", "()Z", |a, c, _| bool_field(a, c, "enabled")),
        prot("add", "(Lorg/havi/ui/HToggleButton;)V", |a, c, _| {
            let (this, button) = (recv(a, "HToggleGroup.add")?, ref_arg(a, 1));
            let known = list::items(c.machine(), this, "buttons").contains(&button);
            if button.is_null() || known {
                return Ok(None);
            }
            list::add(c.machine(), this, "buttons", button)?;
            let on = is_on(c, this, "enabled")?;
            enable(c, button, on)?;
            if visible::state(c, button)? & ACTIONED != 0 {
                select(c, this, button)?;
            }
            enforce(c, this)?;
            Ok(None)
        }),
        prot("remove", "(Lorg/havi/ui/HToggleButton;)V", |a, c, _| {
            let (this, button) = (recv(a, "HToggleGroup.remove")?, ref_arg(a, 1));
            if !list::items(c.machine(), this, "buttons").contains(&button) {
                return Err(bad_argument("not a member of this HToggleGroup"));
            }
            list::remove(c.machine(), this, "buttons", button)?;
            if fget_ref(c.machine(), this, "current")? == button {
                set_current(c, this, JRef::NULL)?;
                enforce(c, this)?;
            }
            Ok(None)
        }),
    ]);

/// The group membership of `HToggleButton`.
pub static MEMBER: Mixin = Mixin {
    fields: &[field("toggleGroup", GROUP_DESC)],
    methods: &[
        m("setToggleGroup", "(Lorg/havi/ui/HToggleGroup;)V", |a, c, _| {
            join(c, recv(a, "setToggleGroup")?, ref_arg(a, 1))
        }),
        m("getToggleGroup", "()Lorg/havi/ui/HToggleGroup;", |a, c, _| ref_field(a, c, "toggleGroup")),
        m("removeToggleGroup", "()V", |a, c, _| join(c, recv(a, "removeToggleGroup")?, JRef::NULL)),
    ],
};

/// Move a button to another group; null leaves the current one.
pub fn join(c: &mut NativeCtx<'_>, button: JRef, group: JRef) -> Ret {
    let old = fget_ref(c.machine(), button, "toggleGroup")?;
    if old == group {
        return Ok(None);
    }
    let desc = "(Lorg/havi/ui/HToggleButton;)V";
    fset(c.machine(), button, "toggleGroup", GROUP_DESC, Value::Ref(group))?;
    for (g, method) in [(old, "remove"), (group, "add")] {
        if !g.is_null() {
            queue::call_void(c.machine(), g, method, desc, &[Value::Ref(button)])?;
        }
    }
    Ok(None)
}

/// Turn a button on or off, keeping its group consistent.
pub fn switch(c: &mut NativeCtx<'_>, button: JRef, on: bool) -> Result<(), JavaFault> {
    let group = fget_ref(c.machine(), button, "toggleGroup")?;
    let current = if group.is_null() { JRef::NULL } else { fget_ref(c.machine(), group, "current")? };
    if on {
        visible::change_state(c, button, ACTIONED, 0)?;
        if !group.is_null() {
            select(c, group, button)?;
        }
        return Ok(());
    }
    if current == button && !button.is_null() {
        if is_on(c, group, "forced")? {
            return Ok(());
        }
        set_current(c, group, JRef::NULL)?;
    }
    visible::change_state(c, button, 0, ACTIONED)
}

fn set_current(c: &mut NativeCtx<'_>, group: JRef, button: JRef) -> Result<(), JavaFault> {
    fset(c.machine(), group, "current", BUTTON, Value::Ref(button))
}

fn select(c: &mut NativeCtx<'_>, group: JRef, button: JRef) -> Result<(), JavaFault> {
    set_current(c, group, button)?;
    for other in list::items(c.machine(), group, "buttons") {
        if other != button {
            visible::change_state(c, other, 0, ACTIONED)?;
        }
    }
    Ok(())
}

/// A group with forced selection always has a button on.
fn enforce(c: &mut NativeCtx<'_>, group: JRef) -> Result<(), JavaFault> {
    if !is_on(c, group, "forced")? || !fget_ref(c.machine(), group, "current")?.is_null() {
        return Ok(());
    }
    match list::items(c.machine(), group, "buttons").first() {
        Some(first) => switch(c, *first, true),
        None => Ok(()),
    }
}

fn enable(c: &mut NativeCtx<'_>, button: JRef, on: bool) -> Result<(), JavaFault> {
    let (set, clear) = if on { (0, DISABLED) } else { (DISABLED, 0) };
    visible::change_state(c, button, set, clear)
}
