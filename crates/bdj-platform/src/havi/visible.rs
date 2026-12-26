//! `HVisible`: per-state content, interaction state and the look that draws them.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{self, bool_field, int_field, ref_field};
use crate::awt::{geom, list};
use crate::gui::{focus, queue};
use crate::natutil::{alloc, fget_bool, fget_i32, fget_ref, fset, int_arg, raise, recv, ref_arg};
use crate::session::Session;
use crate::table::{constant, field, int, m, prot, pub_field, ClassDef, Ret};

use super::component::{bounds_arg, COMPONENT};
use super::fields::{bad_argument, boxed, is_a, set_int, set_ref};

pub const VISIBLE: &str = "org/havi/ui/HVisible";
pub const LOOK: &str = "Lorg/havi/ui/HLook;";
const LAYOUT: &str = "Lorg/havi/ui/HTextLayoutManager;";
const SIZE: &str = "Ljava/awt/Dimension;";
const CHANGES: &str = "(Lorg/havi/ui/HVisible;[Lorg/havi/ui/HChangeData;)V";
const CHANGE: &str = "org/havi/ui/HChangeData";

pub const FIRST_STATE: i32 = 0x80;
pub const ALL_STATES: i32 = 7;
/// The number of interaction states.
pub const STATES: i32 = 8;
pub const FOCUSED: i32 = 1;
pub const ACTIONED: i32 = 2;
pub const DISABLED: i32 = 4;

/// `HVisible` change hints.
pub mod hint {
    pub const TEXT: i32 = 0;
    pub const GRAPHIC: i32 = 1;
    pub const ANIMATE: i32 = 2;
    pub const CONTENT: i32 = 3;
    pub const STATE: i32 = 4;
    pub const CARET: i32 = 5;
    pub const ECHO: i32 = 6;
    pub const EDIT_MODE: i32 = 7;
    pub const MIN_MAX: i32 = 8;
    pub const THUMB: i32 = 9;
    pub const ORIENTATION: i32 = 10;
    pub const TEXT_VALUE: i32 = 11;
    pub const ITEM_VALUE: i32 = 12;
    pub const ADJUSTMENT: i32 = 13;
    pub const LIST_CONTENT: i32 = 14;
    pub const LIST_ICON: i32 = 15;
    pub const LIST_LABEL: i32 = 16;
    pub const LIST_MULTI: i32 = 17;
    pub const LIST_SCROLL: i32 = 18;
    pub const BORDER: i32 = 20;
    pub const REPEAT: i32 = 21;
    pub const POSITION: i32 = 22;
    pub const LIST_SELECTION: i32 = 23;
    pub const UNKNOWN: i32 = 24;
}

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(VISIBLE, COMPONENT)
    .implements(&["org/havi/ui/HState"])
    .fields(&[
        int("HALIGN_LEFT", 0),
        int("HALIGN_CENTER", 1),
        int("HALIGN_RIGHT", 2),
        int("HALIGN_JUSTIFY", 3),
        int("VALIGN_TOP", 0),
        int("VALIGN_CENTER", 4),
        int("VALIGN_BOTTOM", 8),
        int("VALIGN_JUSTIFY", 12),
        int("RESIZE_NONE", 0),
        int("RESIZE_PRESERVE_ASPECT", 1),
        int("RESIZE_ARBITRARY", 2),
        int("NO_BACKGROUND_FILL", 0),
        int("BACKGROUND_FILL", 1),
        int("FIRST_CHANGE", 0),
        int("TEXT_CONTENT_CHANGE", 0),
        int("GRAPHIC_CONTENT_CHANGE", 1),
        int("ANIMATE_CONTENT_CHANGE", 2),
        int("CONTENT_CHANGE", 3),
        int("STATE_CHANGE", 4),
        int("CARET_POSITION_CHANGE", 5),
        int("ECHO_CHAR_CHANGE", 6),
        int("EDIT_MODE_CHANGE", 7),
        int("MIN_MAX_CHANGE", 8),
        int("THUMB_OFFSETS_CHANGE", 9),
        int("ORIENTATION_CHANGE", 10),
        int("TEXT_VALUE_CHANGE", 11),
        int("ITEM_VALUE_CHANGE", 12),
        int("ADJUSTMENT_VALUE_CHANGE", 13),
        int("LIST_CONTENT_CHANGE", 14),
        int("LIST_ICONSIZE_CHANGE", 15),
        int("LIST_LABELSIZE_CHANGE", 16),
        int("LIST_MULTISELECTION_CHANGE", 17),
        int("LIST_SCROLLPOSITION_CHANGE", 18),
        int("SIZE_CHANGE", 19),
        int("BORDER_CHANGE", 20),
        int("REPEAT_COUNT_CHANGE", 21),
        int("ANIMATION_POSITION_CHANGE", 22),
        int("LIST_SELECTION_CHANGE", 23),
        int("UNKNOWN_CHANGE", 24),
        int("LAST_CHANGE", 24),
        int("NO_DEFAULT_WIDTH", -1),
        int("NO_DEFAULT_HEIGHT", -1),
        constant("NO_DEFAULT_SIZE", SIZE),
        field("look", LOOK),
        field("textLayout", LAYOUT),
        field("content", "[Ljava/lang/Object;"),
        field("state", "I"),
        field("backgroundMode", "I"),
        field("borders", "Z"),
        field("halign", "I"),
        field("valign", "I"),
        field("resizeMode", "I"),
        field("defaultSize", SIZE),
        field("lookKeys", "[Ljava/lang/Object;"),
        field("lookValues", "[Ljava/lang/Object;"),
    ])
    .clinit(|c| {
        let none = geom::new_dimension(c.machine(), -1, -1)?;
        c.set_static(VISIBLE, "NO_DEFAULT_SIZE", SIZE, Value::Ref(none))
    })
    .methods(&[
        m("<init>", "()V", |a, c, _| {
            init(c, recv(a, "HVisible.<init>")?, JRef::NULL, [0; 4])?;
            Ok(None)
        }),
        m("<init>", "(Lorg/havi/ui/HLook;)V", |a, c, _| {
            init(c, recv(a, "HVisible.<init>")?, ref_arg(a, 1), [0; 4])?;
            Ok(None)
        }),
        m("<init>", "(Lorg/havi/ui/HLook;IIII)V", |a, c, _| {
            init(c, recv(a, "HVisible.<init>")?, ref_arg(a, 1), bounds_arg(a, 2))?;
            Ok(None)
        }),
        m("isFocusTraversable", "()Z", |a, c, _| {
            let yes = takes_focus(c, recv(a, "HVisible.isFocusTraversable")?)?;
            Ok(Some(Value::Int(yes as i32)))
        }),
        m("requestFocus", "()V", |a, c, s| {
            let this = recv(a, "HVisible.requestFocus")?;
            focus::request_focus(c.machine(), s, this)?;
            // Menus read the state back before the focus event is delivered.
            if takes_focus(c, this)? {
                change_state(c, this, FOCUSED, 0)?;
            }
            Ok(None)
        }),
        m("paint", "(Ljava/awt/Graphics;)V", |a, c, _| {
            let this = recv(a, "HVisible.paint")?;
            let look = fget_ref(c.machine(), this, "look")?;
            if !look.is_null() {
                let state = Value::Int(state(c, this)?);
                let args = [Value::Ref(ref_arg(a, 1)), Value::Ref(this), state];
                let desc = "(Ljava/awt/Graphics;Lorg/havi/ui/HVisible;I)V";
                queue::call_void(c.machine(), look, "showLook", desc, &args)?;
            }
            Ok(None)
        }),
        m("update", "(Ljava/awt/Graphics;)V", |a, c, _| {
            let this = recv(a, "HVisible.update")?;
            let bg = component::inherited_attr(c.machine(), this, "background")?;
            queue::call_void(c.machine(), ref_arg(a, 1), "setColor", "(Ljava/awt/Color;)V", &[Value::Ref(bg)])?;
            queue::call_void(c.machine(), this, "paint", "(Ljava/awt/Graphics;)V", &a[1..])?;
            Ok(None)
        }),
        m("setTextContent", "(Ljava/lang/String;I)V", |a, c, _| put_content(a, c, hint::TEXT)),
        m("setGraphicContent", "(Ljava/awt/Image;I)V", |a, c, _| put_content(a, c, hint::GRAPHIC)),
        m("setAnimateContent", "([Ljava/awt/Image;I)V", |a, c, _| put_content(a, c, hint::ANIMATE)),
        m("setContent", "(Ljava/lang/Object;I)V", |a, c, _| put_content(a, c, hint::CONTENT)),
        m("getTextContent", "(I)Ljava/lang/String;", |a, c, _| typed_content(a, c, "java/lang/String")),
        m("getGraphicContent", "(I)Ljava/awt/Image;", |a, c, _| typed_content(a, c, "java/awt/Image")),
        m("getAnimateContent", "(I)[Ljava/awt/Image;", |a, c, _| typed_content(a, c, "[Ljava/awt/Image;")),
        m("getContent", "(I)Ljava/lang/Object;", |a, c, _| typed_content(a, c, "java/lang/Object")),
        m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| set_look(a, c, s, "org/havi/ui/HLook")),
        m("getLook", "()Lorg/havi/ui/HLook;", |a, c, _| ref_field(a, c, "look")),
        m("getPreferredSize", "()Ljava/awt/Dimension;", |a, c, _| look_size(a, c, "getPreferredSize")),
        m("getMaximumSize", "()Ljava/awt/Dimension;", |a, c, _| look_size(a, c, "getMaximumSize")),
        m("getMinimumSize", "()Ljava/awt/Dimension;", |a, c, _| look_size(a, c, "getMinimumSize")),
        prot("setInteractionState", "(I)V", |a, c, _| {
            let this = recv(a, "HVisible.setInteractionState")?;
            let old = state(c, this)?;
            if old != int_arg(a, 1) {
                set_int(a, c, "state")?;
                changed_int(c, this, hint::STATE, old)?;
            }
            Ok(None)
        }),
        m("getInteractionState", "()I", |a, c, _| int_field(a, c, "state")),
        m("setTextLayoutManager", "(Lorg/havi/ui/HTextLayoutManager;)V", |a, c, _| {
            set_ref(a, c, "textLayout", LAYOUT)
        }),
        m("getTextLayoutManager", "()Lorg/havi/ui/HTextLayoutManager;", |a, c, _| ref_field(a, c, "textLayout")),
        m("getBackgroundMode", "()I", |a, c, _| int_field(a, c, "backgroundMode")),
        m("setBackgroundMode", "(I)V", |a, c, _| {
            one_of(int_arg(a, 1), &[0, 1], "background mode")?;
            set_int(a, c, "backgroundMode")
        }),
        m("isOpaque", "()Z", |a, c, _| {
            let this = recv(a, "HVisible.isOpaque")?;
            let look = fget_ref(c.machine(), this, "look")?;
            if look.is_null() {
                return Ok(Some(Value::Int(0)));
            }
            c.call_method(look, "isOpaque", "(Lorg/havi/ui/HVisible;)Z", &a[..1]).map(Some)
        }),
        m("setDefaultSize", "(Ljava/awt/Dimension;)V", |a, c, _| set_ref(a, c, "defaultSize", SIZE)),
        m("getDefaultSize", "()Ljava/awt/Dimension;", |a, c, _| ref_field(a, c, "defaultSize")),
        m("getLookData", "(Ljava/lang/Object;)Ljava/lang/Object;", |a, c, _| {
            let this = recv(a, "HVisible.getLookData")?;
            let at = look_data_index(c, this, ref_arg(a, 1))?;
            let values = list::items(c.machine(), this, "lookValues");
            Ok(focus::opt_ref(at.and_then(|i| values.get(i).copied())))
        }),
        m("setLookData", "(Ljava/lang/Object;Ljava/lang/Object;)V", set_look_data),
        m("setHorizontalAlignment", "(I)V", |a, c, _| set_option(a, c, "halign", &[0, 1, 2, 3])),
        m("getHorizontalAlignment", "()I", |a, c, _| int_field(a, c, "halign")),
        m("setVerticalAlignment", "(I)V", |a, c, _| set_option(a, c, "valign", &[0, 4, 8, 12])),
        m("getVerticalAlignment", "()I", |a, c, _| int_field(a, c, "valign")),
        m("setResizeMode", "(I)V", |a, c, _| set_option(a, c, "resizeMode", &[0, 1, 2])),
        m("getResizeMode", "()I", |a, c, _| int_field(a, c, "resizeMode")),
        m("setEnabled", "(Z)V", |a, c, _| {
            let this = recv(a, "HVisible.setEnabled")?;
            let on = int_arg(a, 1) != 0;
            super::component::set_enabled(c, this, on)?;
            let (set, clear) = if on { (0, DISABLED) } else { (DISABLED, 0) };
            change_state(c, this, set, clear)?;
            if !on {
                super::navigate::leave_mode(c, this)?;
            }
            Ok(None)
        }),
        m("setBordersEnabled", "(Z)V", set_borders),
        m("getBordersEnabled", "()Z", |a, c, _| bool_field(a, c, "borders")),
    ])];

pub const CHANGE_DATA: ClassDef = ClassDef::class(CHANGE, "java/lang/Object")
    .fields(&[pub_field("hint", "I"), pub_field("data", "Ljava/lang/Object;")])
    .methods(&[m("<init>", "(ILjava/lang/Object;)V", |a, c, _| {
        let this = recv(a, "HChangeData.<init>")?;
        fset(c.machine(), this, "hint", "I", Value::Int(int_arg(a, 1)))?;
        fset(c.machine(), this, "data", "Ljava/lang/Object;", Value::Ref(ref_arg(a, 2)))?;
        Ok(None)
    })]);

pub fn init(
    c: &mut NativeCtx<'_>,
    this: JRef,
    look: JRef,
    bounds: [i32; 4],
) -> Result<(), JavaFault> {
    super::component::init(c, this, bounds)?;
    let layout = alloc(c.machine(), super::textlayout::DEFAULT_LAYOUT)?;
    c.ensure_class_initialized(VISIBLE)?;
    let unset = c.get_static(VISIBLE, "NO_DEFAULT_SIZE", SIZE)?;
    let machine = c.machine();
    list::set(machine, this, "content", &[JRef::NULL; STATES as usize])?;
    fset(machine, this, "look", LOOK, Value::Ref(look))?;
    fset(machine, this, "textLayout", LAYOUT, Value::Ref(layout))?;
    fset(machine, this, "defaultSize", SIZE, unset)?;
    fset(machine, this, "state", "I", Value::Int(FIRST_STATE))?;
    fset(machine, this, "borders", "Z", Value::Int(1))
}

pub fn state(c: &mut NativeCtx<'_>, this: JRef) -> Result<i32, JavaFault> {
    fget_i32(c.machine(), this, "state")
}

/// Set and clear bits of the interaction state.
pub fn change_state(
    c: &mut NativeCtx<'_>,
    this: JRef,
    set: i32,
    clear: i32,
) -> Result<(), JavaFault> {
    let old = state(c, this)?;
    let new = (old | set) & !clear;
    if new == old {
        return Ok(());
    }
    queue::call_void(c.machine(), this, "setInteractionState", "(I)V", &[Value::Int(new)])
}

/// Tell the look what changed.
pub fn changed(
    c: &mut NativeCtx<'_>,
    this: JRef,
    kind: i32,
    old: JRef,
) -> Result<(), JavaFault> {
    let look = fget_ref(c.machine(), this, "look")?;
    if look.is_null() {
        return Ok(());
    }
    let change = alloc(c.machine(), CHANGE)?;
    fset(c.machine(), change, "hint", "I", Value::Int(kind))?;
    fset(c.machine(), change, "data", "Ljava/lang/Object;", Value::Ref(old))?;
    let all = list::new_array(c.machine(), CHANGE, &[change])?;
    let args = [Value::Ref(this), Value::Ref(all)];
    queue::call_void(c.machine(), look, "widgetChanged", CHANGES, &args)
}

/// [`changed`] from an old `int` value.
pub fn changed_int(
    c: &mut NativeCtx<'_>,
    this: JRef,
    kind: i32,
    old: i32,
) -> Result<(), JavaFault> {
    let old = boxed(c, old)?;
    changed(c, this, kind, old)
}

/// Replace the content of one state, or of all of them.
pub fn set_content(
    c: &mut NativeCtx<'_>,
    this: JRef,
    content: JRef,
    state: i32,
    kind: i32,
) -> Result<(), JavaFault> {
    let mut all = list::items(c.machine(), this, "content");
    let mut old = vec![boxed(c, state)?];
    old.extend(&all);
    if state == ALL_STATES {
        all.fill(content);
    } else {
        all[slot(state)?] = content;
    }
    list::set(c.machine(), this, "content", &all)?;
    let old = list::new_array(c.machine(), "java/lang/Object", &old)?;
    changed(c, this, kind, old)
}

/// Fill states of a widget under construction, which has nobody to tell yet.
pub fn fill_content(
    c: &mut NativeCtx<'_>,
    this: JRef,
    content: JRef,
    states: &[i32],
) -> Result<(), JavaFault> {
    let mut all = list::items(c.machine(), this, "content");
    for s in states {
        all[slot(*s)?] = content;
    }
    list::set(c.machine(), this, "content", &all)
}

pub fn content(c: &mut NativeCtx<'_>, this: JRef, state: i32) -> Result<JRef, JavaFault> {
    let i = slot(state)?;
    Ok(list::items(c.machine(), this, "content").get(i).copied().unwrap_or(JRef::NULL))
}

fn slot(state: i32) -> Result<usize, JavaFault> {
    if (FIRST_STATE..FIRST_STATE + STATES).contains(&state) {
        Ok((state - FIRST_STATE) as usize)
    } else {
        Err(bad_argument(format!("interaction state {state:#x}")))
    }
}

fn put_content(a: &[Value], c: &mut NativeCtx<'_>, kind: i32) -> Ret {
    set_content(c, recv(a, "HVisible.setContent")?, ref_arg(a, 1), int_arg(a, 2), kind)?;
    Ok(None)
}

fn typed_content(a: &[Value], c: &mut NativeCtx<'_>, class: &str) -> Ret {
    let o = content(c, recv(a, "HVisible.getContent")?, int_arg(a, 1))?;
    let fits = o.is_null() || c.value_assignable(&Value::Ref(o), class)?;
    Ok(focus::opt_ref(fits.then_some(o)))
}

/// `setLook` for a widget that only works with looks of one class.
pub fn set_look(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, class: &str) -> Ret {
    let (this, look) = (recv(a, "HVisible.setLook")?, ref_arg(a, 1));
    if !look.is_null() && !is_a(c, look, class)? {
        raise(c, "org/havi/ui/HInvalidLookException", "()V", &[])?;
        return Ok(None);
    }
    fset(c.machine(), this, "look", LOOK, Value::Ref(look))?;
    component::repaint_all(c.machine(), s, this)?;
    Ok(None)
}

fn look_size(a: &[Value], c: &mut NativeCtx<'_>, method: &str) -> Ret {
    let this = recv(a, method)?;
    let look = fget_ref(c.machine(), this, "look")?;
    if look.is_null() {
        let g = component::geometry(c.machine(), this)?;
        return Ok(Some(Value::Ref(geom::new_dimension(c.machine(), g.w, g.h)?)));
    }
    c.call_method(look, method, "(Lorg/havi/ui/HVisible;)Ljava/awt/Dimension;", &a[..1]).map(Some)
}

fn takes_focus(c: &mut NativeCtx<'_>, this: JRef) -> Result<bool, JavaFault> {
    Ok(is_a(c, this, "org/havi/ui/HNavigable")?
        || is_a(c, this, "org/havi/ui/HSelectionInputPreferred")?)
}

pub fn one_of(v: i32, known: &[i32], what: &str) -> Result<(), JavaFault> {
    if known.contains(&v) { Ok(()) } else { Err(bad_argument(format!("{what} {v}"))) }
}

fn set_option(a: &[Value], c: &mut NativeCtx<'_>, name: &str, known: &[i32]) -> Ret {
    one_of(int_arg(a, 1), known, name)?;
    set_int(a, c, name)?;
    changed_int(c, recv(a, name)?, hint::UNKNOWN, hint::UNKNOWN)?;
    Ok(None)
}

fn set_borders(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "HVisible.setBordersEnabled")?;
    let (old, on) = (fget_bool(c.machine(), this, "borders")?, (int_arg(a, 1) != 0) as i32);
    if old == on {
        return Ok(None);
    }
    fset(c.machine(), this, "borders", "Z", Value::Int(on))?;
    let old = c
        .machine()
        .invoke_static("java/lang/Boolean", "valueOf", "(Z)Ljava/lang/Boolean;", &[Value::Int(old)])
        .map_err(crate::natutil::jf)?;
    if let Some(Value::Ref(old)) = old {
        changed(c, this, hint::BORDER, old)?;
    }
    Ok(None)
}

fn look_data_index(
    c: &mut NativeCtx<'_>,
    this: JRef,
    key: JRef,
) -> Result<Option<usize>, JavaFault> {
    for (i, k) in list::items(c.machine(), this, "lookKeys").into_iter().enumerate() {
        let same = c.call_method(k, "equals", "(Ljava/lang/Object;)Z", &[Value::Ref(key)])?;
        if same == Value::Int(1) {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

fn set_look_data(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, key, value) = (recv(a, "HVisible.setLookData")?, ref_arg(a, 1), ref_arg(a, 2));
    if key.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let at = look_data_index(c, this, key)?;
    let mut keys = list::items(c.machine(), this, "lookKeys");
    let mut values = list::items(c.machine(), this, "lookValues");
    if let Some(i) = at {
        keys.remove(i);
        values.remove(i);
    }
    if !value.is_null() {
        keys.push(key);
        values.push(value);
    }
    list::set(c.machine(), this, "lookKeys", &keys)?;
    list::set(c.machine(), this, "lookValues", &values)?;
    Ok(None)
}
