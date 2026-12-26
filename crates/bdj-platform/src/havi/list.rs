//! `HListGroup` and `HListElement`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{bool_field, int_field, ref_field};
use crate::awt::event::FOCUS_LOST;
use crate::awt::{geom, list as refs};
use crate::gui::focus::opt_ref;
use crate::gui::queue;
use crate::natutil::{fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, int, m, prot, ClassDef, Mixin, Ret};

use super::component::bounds_arg;
use super::event::{new_event, ITEM};
use super::fields::{bad_argument, listen, notify, set_ref, unlisten};
use super::look::look_accessors;
use super::navigate::{consume, focus_changed, is_on, pressed, process_key, ENTER, NAVIGABLE};
use super::orient::{Axis, ORIENTABLE, TOP_TO_BOTTOM};
use super::range::{PAGE_DOWN, PAGE_UP};
use super::visible::{self, hint};
use super::{listlook, look, sound};

pub const GROUP: &str = "org/havi/ui/HListGroup";
const ELEMENT_NAME: &str = "org/havi/ui/HListElement";
const SIZE: &str = "Ljava/awt/Dimension;";
const EVENT: &str = "(Lorg/havi/ui/event/HItemEvent;)V";
const LISTENER: &str = "(Lorg/havi/ui/event/HItemListener;)V";
/// `ITEM_NOT_FOUND`, which is also `ADD_INDEX_END`.
const NOT_FOUND: i32 = -1;

const START: i32 = ITEM;
const TOGGLE: i32 = ITEM + 1;
const SELECTED: i32 = ITEM + 2;
const CLEARED: i32 = ITEM + 3;
const SELECTION_CLEARED: i32 = ITEM + 4;
const SET_CURRENT: i32 = ITEM + 5;
const SET_PREVIOUS: i32 = ITEM + 6;
const SET_NEXT: i32 = ITEM + 7;
const SCROLL_MORE: i32 = ITEM + 8;
const SCROLL_LESS: i32 = ITEM + 9;
const SCROLL_PAGE_MORE: i32 = ITEM + 10;
const SCROLL_PAGE_LESS: i32 = ITEM + 11;
const END: i32 = ITEM + 12;

static LOOK: Mixin = look_accessors!(GROUP, "org/havi/ui/HListGroupLook");

pub const ELEMENT: ClassDef = ClassDef::class(ELEMENT_NAME, "java/lang/Object")
    .fields(&[field("label", "Ljava/lang/String;"), field("icon", "Ljava/awt/Image;")])
    .methods(&[
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| set_ref(a, c, "label", "Ljava/lang/String;")),
        m("<init>", "(Ljava/awt/Image;Ljava/lang/String;)V", |a, c, _| {
            let this = recv(a, "HListElement.<init>")?;
            fset(c.machine(), this, "label", "Ljava/lang/String;", Value::Ref(ref_arg(a, 2)))?;
            set_ref(a, c, "icon", "Ljava/awt/Image;")
        }),
        m("getLabel", "()Ljava/lang/String;", |a, c, _| ref_field(a, c, "label")),
        m("getIcon", "()Ljava/awt/Image;", |a, c, _| ref_field(a, c, "icon")),
        m("setLabel", "(Ljava/lang/String;)V", |a, c, _| set_ref(a, c, "label", "Ljava/lang/String;")),
        m("setIcon", "(Ljava/awt/Image;)V", |a, c, _| set_ref(a, c, "icon", "Ljava/awt/Image;")),
    ]);

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(GROUP, visible::VISIBLE)
    .implements(&["org/havi/ui/HItemValue"])
    .with(&[&LOOK, &NAVIGABLE, &ORIENTABLE, &CONTENT])
    .fields(&[
        int("ITEM_NOT_FOUND", NOT_FOUND),
        int("ADD_INDEX_END", NOT_FOUND),
        int("DEFAULT_LABEL_WIDTH", -1),
        int("DEFAULT_LABEL_HEIGHT", -2),
        int("DEFAULT_ICON_WIDTH", -3),
        int("DEFAULT_ICON_HEIGHT", -4),
        field("iconSize", SIZE),
        field("labelSize", SIZE),
        field("selectionMode", "Z"),
        field("itemListeners", "[Ljava/lang/Object;"),
        field("selectionSound", sound::DESC),
    ])
    .methods(&[
        m("<init>", "()V", init),
        m("<init>", "([Lorg/havi/ui/HListElement;)V", init),
        m("<init>", "([Lorg/havi/ui/HListElement;IIII)V", init),
        m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| visible::set_look(a, c, s, listlook::LOOK)),
        m("getScrollPosition", "()I", |a, c, _| int_field(a, c, "scroll")),
        m("setScrollPosition", "(I)V", |a, c, _| {
            let this = recv(a, "HListGroup.setScrollPosition")?;
            let to = checked(c, this, int_arg(a, 1))?;
            scroll_to(c, this, to as i32)?;
            Ok(None)
        }),
        m("getIconSize", "()Ljava/awt/Dimension;", |a, c, _| size(a, c, "iconSize", (-3, -4))),
        m("setIconSize", "(Ljava/awt/Dimension;)V", |a, c, _| {
            set_size(a, c, "iconSize", hint::LIST_ICON)
        }),
        m("getLabelSize", "()Ljava/awt/Dimension;", |a, c, _| size(a, c, "labelSize", (-1, -2))),
        m("setLabelSize", "(Ljava/awt/Dimension;)V", |a, c, _| {
            set_size(a, c, "labelSize", hint::LIST_LABEL)
        }),
        m("addItemListener", LISTENER, |a, c, _| listen(a, c, "itemListeners")),
        m("removeItemListener", LISTENER, |a, c, _| unlisten(a, c, "itemListeners")),
        m("setSelectionSound", "(Lorg/havi/ui/HSound;)V", |a, c, _| {
            set_ref(a, c, "selectionSound", sound::DESC)
        }),
        m("getSelectionSound", "()Lorg/havi/ui/HSound;", |a, c, _| ref_field(a, c, "selectionSound")),
        m("getSelectionMode", "()Z", |a, c, _| bool_field(a, c, "selectionMode")),
        m("setSelectionMode", "(Z)V", |a, c, _| {
            set_mode(c, recv(a, "HListGroup.setSelectionMode")?, int_arg(a, 1) != 0)?;
            Ok(None)
        }),
        m("processHItemEvent", EVENT, process_item),
        m("processHFocusEvent", "(Lorg/havi/ui/event/HFocusEvent;)V", |a, c, _| {
            let (this, e) = (recv(a, "HListGroup.processHFocusEvent")?, ref_arg(a, 1));
            if fget_i32(c.machine(), e, "id")? == FOCUS_LOST {
                leave(c, this)?;
            }
            focus_changed(c, this, e)?;
            Ok(None)
        }),
        prot("processKeyEvent", "(Ljava/awt/event/KeyEvent;)V", key),
    ])];

/// The elements, the current one and the selection.
static CONTENT: Mixin = Mixin {
    fields: &[
        field("items", "[Ljava/lang/Object;"),
        field("selected", "[Ljava/lang/Object;"),
        field("current", "I"),
        field("scroll", "I"),
        field("multiSelection", "Z"),
    ],
    methods: &[
        m("getListContent", "()[Lorg/havi/ui/HListElement;", |a, c, _| {
            let all = items(c, recv(a, "getListContent")?);
            element_array(c, &all)
        }),
        m("setListContent", "([Lorg/havi/ui/HListElement;)V", |a, c, _| {
            let all = refs::array_items(c.machine(), ref_arg(a, 1));
            replace(c, recv(a, "setListContent")?, &all, NOT_FOUND)?;
            Ok(None)
        }),
        m("addItem", "(Lorg/havi/ui/HListElement;I)V", |a, c, _| {
            add(c, recv(a, "addItem")?, &[ref_arg(a, 1)], int_arg(a, 2))
        }),
        m("addItems", "([Lorg/havi/ui/HListElement;I)V", |a, c, _| {
            let new = refs::array_items(c.machine(), ref_arg(a, 1));
            add(c, recv(a, "addItems")?, &new, int_arg(a, 2))
        }),
        m("getItem", "(I)Lorg/havi/ui/HListElement;", |a, c, _| {
            let this = recv(a, "getItem")?;
            let i = checked(c, this, int_arg(a, 1))?;
            Ok(Some(Value::Ref(items(c, this)[i])))
        }),
        m("getIndex", "(Lorg/havi/ui/HListElement;)I", |a, c, _| {
            let at = items(c, recv(a, "getIndex")?).iter().position(|i| *i == ref_arg(a, 1));
            Ok(Some(Value::Int(at.map_or(NOT_FOUND, |i| i as i32))))
        }),
        m("getNumItems", "()I", |a, c, _| {
            Ok(Some(Value::Int(items(c, recv(a, "getNumItems")?).len() as i32)))
        }),
        m("removeItem", "(I)Lorg/havi/ui/HListElement;", |a, c, _| {
            let this = recv(a, "removeItem")?;
            let at = checked(c, this, int_arg(a, 1))?;
            let mut all = items(c, this);
            let gone = all.remove(at);
            let current = current(c, this)?;
            replace(c, this, &all, if (at as i32) < current { current - 1 } else { current })?;
            Ok(Some(Value::Ref(gone)))
        }),
        m("removeAllItems", "()V", |a, c, _| {
            replace(c, recv(a, "removeAllItems")?, &[], NOT_FOUND)?;
            Ok(None)
        }),
        m("getCurrentIndex", "()I", |a, c, _| int_field(a, c, "current")),
        m("getCurrentItem", "()Lorg/havi/ui/HListElement;", |a, c, _| {
            Ok(opt_ref(current_item(c, recv(a, "getCurrentItem")?)?))
        }),
        m("setCurrentItem", "(I)Z", |a, c, _| {
            let this = recv(a, "setCurrentItem")?;
            let (old, to) = (current(c, this)?, int_arg(a, 1));
            let valid = usize::try_from(to).is_ok_and(|i| i < items(c, this).len());
            if !valid || old == to {
                return Ok(Some(Value::Int(0)));
            }
            move_to(c, this, to)?;
            let item = current_item(c, this)?.unwrap_or(JRef::NULL);
            send(c, this, SET_CURRENT, item)?;
            Ok(Some(Value::Int(1)))
        }),
        m("getSelectionIndices", "()[I", |a, c, _| {
            let this = recv(a, "getSelectionIndices")?;
            let all = items(c, this);
            let at: Vec<i32> = selection(c, this)
                .iter()
                .filter_map(|s| all.iter().position(|i| i == s))
                .map(|i| i as i32)
                .collect();
            if at.is_empty() {
                return Ok(opt_ref(None));
            }
            Ok(Some(Value::Ref(refs::new_int_array(c.machine(), &at)?)))
        }),
        m("getSelection", "()[Lorg/havi/ui/HListElement;", |a, c, _| {
            let chosen = selection(c, recv(a, "getSelection")?);
            element_array(c, &chosen)
        }),
        m("clearSelection", "()V", |a, c, _| {
            let this = recv(a, "clearSelection")?;
            if !selection(c, this).is_empty() {
                store_selection(c, this, &[])?;
                send(c, this, SELECTION_CLEARED, JRef::NULL)?;
            }
            Ok(None)
        }),
        m("getNumSelected", "()I", |a, c, _| {
            Ok(Some(Value::Int(selection(c, recv(a, "getNumSelected")?).len() as i32)))
        }),
        m("getMultiSelection", "()Z", |a, c, _| bool_field(a, c, "multiSelection")),
        m("setMultiSelection", "(Z)V", |a, c, _| {
            let this = recv(a, "setMultiSelection")?;
            let on = int_arg(a, 1) != 0;
            fset(c.machine(), this, "multiSelection", "Z", Value::Int(on as i32))?;
            visible::changed_int(c, this, hint::LIST_MULTI, 0)?;
            let chosen = selection(c, this);
            if !on && chosen.len() > 1 {
                store_selection(c, this, &chosen[..1])?;
            }
            Ok(None)
        }),
        m("setItemSelected", "(IZ)V", |a, c, _| {
            let this = recv(a, "setItemSelected")?;
            let at = checked(c, this, int_arg(a, 1))?;
            let item = items(c, this)[at];
            let on = int_arg(a, 2) != 0;
            if select(c, this, item, on)? {
                send(c, this, if on { SELECTED } else { CLEARED }, item)?;
            }
            Ok(None)
        }),
        m("isItemSelected", "(I)Z", |a, c, _| {
            let this = recv(a, "isItemSelected")?;
            let at = checked(c, this, int_arg(a, 1))?;
            let item = items(c, this)[at];
            Ok(Some(Value::Int(selection(c, this).contains(&item) as i32)))
        }),
    ],
};

fn init(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "HListGroup.<init>")?;
    let look = look::default_look(c, s, GROUP, listlook::LOOK)?;
    visible::init(c, this, look, if a.len() > 2 { bounds_arg(a, 2) } else { [0; 4] })?;
    fset(c.machine(), this, "orientation", "I", Value::Int(TOP_TO_BOTTOM))?;
    let all = refs::array_items(c.machine(), ref_arg(a, 1));
    replace(c, this, &all, NOT_FOUND)?;
    Ok(None)
}

fn items(c: &mut NativeCtx<'_>, this: JRef) -> Vec<JRef> {
    refs::items(c.machine(), this, "items")
}

fn selection(c: &mut NativeCtx<'_>, this: JRef) -> Vec<JRef> {
    refs::items(c.machine(), this, "selected")
}

pub fn current(c: &mut NativeCtx<'_>, this: JRef) -> Result<i32, JavaFault> {
    fget_i32(c.machine(), this, "current")
}

fn current_item(c: &mut NativeCtx<'_>, this: JRef) -> Result<Option<JRef>, JavaFault> {
    let at = usize::try_from(current(c, this)?).ok();
    Ok(at.and_then(|i| items(c, this).get(i).copied()))
}

/// An element array, or null when there is nothing in it.
fn element_array(c: &mut NativeCtx<'_>, all: &[JRef]) -> Ret {
    if all.is_empty() {
        return Ok(opt_ref(None));
    }
    Ok(Some(Value::Ref(refs::new_array(c.machine(), ELEMENT_NAME, all)?)))
}

fn checked(c: &mut NativeCtx<'_>, this: JRef, i: i32) -> Result<usize, JavaFault> {
    usize::try_from(i)
        .ok()
        .filter(|i| *i < items(c, this).len())
        .ok_or_else(|| bad_argument(format!("list index {i}")))
}

/// Replace the elements. `current` is kept inside the list; a list that has any elements
/// has a current one.
fn replace(
    c: &mut NativeCtx<'_>,
    this: JRef,
    all: &[JRef],
    current: i32,
) -> Result<(), JavaFault> {
    if all.contains(&JRef::NULL) {
        return Err(bad_argument("null HListElement"));
    }
    refs::set(c.machine(), this, "items", all)?;
    let chosen: Vec<JRef> = selection(c, this).into_iter().filter(|s| all.contains(s)).collect();
    refs::set(c.machine(), this, "selected", &chosen)?;
    let last = all.len() as i32 - 1;
    let current = if last < 0 { NOT_FOUND } else { current.clamp(0, last) };
    fset(c.machine(), this, "current", "I", Value::Int(current))?;
    let scroll = fget_i32(c.machine(), this, "scroll")?.clamp(0, last.max(0));
    fset(c.machine(), this, "scroll", "I", Value::Int(scroll))?;
    visible::changed_int(c, this, hint::LIST_CONTENT, 0)
}

fn add(c: &mut NativeCtx<'_>, this: JRef, new: &[JRef], index: i32) -> Ret {
    let mut all = items(c, this);
    let at = if index == NOT_FOUND { all.len() as i32 } else { index };
    let Some(slot) = usize::try_from(at).ok().filter(|i| *i <= all.len()) else {
        return Err(bad_argument(format!("list index {index}")));
    };
    let old = current(c, this)?;
    all.splice(slot..slot, new.iter().copied());
    replace(c, this, &all, if at <= old { old + new.len() as i32 } else { old })?;
    Ok(None)
}

fn scroll_to(c: &mut NativeCtx<'_>, this: JRef, to: i32) -> Result<(), JavaFault> {
    let old = fget_i32(c.machine(), this, "scroll")?;
    if old == to {
        return Ok(());
    }
    fset(c.machine(), this, "scroll", "I", Value::Int(to))?;
    visible::changed_int(c, this, hint::LIST_SCROLL, old)
}

/// Make another element current and scroll it into view.
fn move_to(c: &mut NativeCtx<'_>, this: JRef, to: i32) -> Result<(), JavaFault> {
    let old = current(c, this)?;
    fset(c.machine(), this, "current", "I", Value::Int(to))?;
    let room = listlook::visible_count(c, this)?;
    let scroll = fget_i32(c.machine(), this, "scroll")?;
    scroll_to(c, this, scroll.clamp((to + 1 - room).max(0), to))?;
    visible::changed_int(c, this, hint::ITEM_VALUE, old)
}

fn store_selection(c: &mut NativeCtx<'_>, this: JRef, new: &[JRef]) -> Result<(), JavaFault> {
    refs::set(c.machine(), this, "selected", new)?;
    visible::changed_int(c, this, hint::LIST_SELECTION, 0)
}

/// Select or deselect an element; without multi-selection the others are deselected.
fn select(
    c: &mut NativeCtx<'_>,
    this: JRef,
    item: JRef,
    on: bool,
) -> Result<bool, JavaFault> {
    let mut chosen = selection(c, this);
    if chosen.contains(&item) == on {
        return Ok(false);
    }
    if !on {
        chosen.retain(|i| *i != item);
    } else if is_on(c, this, "multiSelection")? {
        chosen.push(item);
        let all = items(c, this);
        chosen.sort_by_key(|s| all.iter().position(|i| i == s));
    } else {
        chosen = vec![item];
    }
    store_selection(c, this, &chosen)?;
    Ok(true)
}

fn set_mode(c: &mut NativeCtx<'_>, this: JRef, on: bool) -> Result<(), JavaFault> {
    fset(c.machine(), this, "selectionMode", "Z", Value::Int(on as i32))?;
    visible::changed_int(c, this, hint::UNKNOWN, 0)
}

fn size(a: &[Value], c: &mut NativeCtx<'_>, name: &str, default: (i32, i32)) -> Ret {
    let size = fget_ref(c.machine(), recv(a, name)?, name)?;
    if !size.is_null() {
        return Ok(Some(Value::Ref(size)));
    }
    Ok(Some(Value::Ref(geom::new_dimension(c.machine(), default.0, default.1)?)))
}

fn set_size(a: &[Value], c: &mut NativeCtx<'_>, name: &str, kind: i32) -> Ret {
    set_ref(a, c, name, SIZE)?;
    visible::changed_int(c, recv(a, name)?, kind, 0)?;
    Ok(None)
}

/// End the mode ENTER starts, if it is on.
pub fn leave(c: &mut NativeCtx<'_>, this: JRef) -> Result<(), JavaFault> {
    if is_on(c, this, "selectionMode")? { send(c, this, END, JRef::NULL) } else { Ok(()) }
}

fn send(c: &mut NativeCtx<'_>, this: JRef, id: i32, item: JRef) -> Result<(), JavaFault> {
    let e = new_event(c, "org/havi/ui/event/HItemEvent", this, id)?;
    fset(c.machine(), e, "item", "Ljava/lang/Object;", Value::Ref(item))?;
    queue::call_void(c.machine(), this, "processHItemEvent", EVENT, &[Value::Ref(e)])
}

fn process_item(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, e) = (recv(a, "processHItemEvent")?, ref_arg(a, 1));
    let id = fget_i32(c.machine(), e, "id")?;
    let last = items(c, this).len() as i32 - 1;
    match id {
        START | END => set_mode(c, this, id == START)?,
        TOGGLE => {
            if let Some(item) = current_item(c, this)? {
                let on = !selection(c, this).contains(&item);
                select(c, this, item, on)?;
            }
        }
        SET_PREVIOUS | SET_NEXT if last >= 0 => {
            let by = if id == SET_NEXT { 1 } else { -1 };
            let to = current(c, this)? + by;
            if (0..=last).contains(&to) {
                move_to(c, this, to)?;
            }
        }
        SCROLL_MORE | SCROLL_LESS | SCROLL_PAGE_MORE | SCROLL_PAGE_LESS if last >= 0 => {
            let page = matches!(id, SCROLL_PAGE_MORE | SCROLL_PAGE_LESS);
            let step = if page { listlook::visible_count(c, this)? } else { 1 };
            let by = if matches!(id, SCROLL_MORE | SCROLL_PAGE_MORE) { step } else { -step };
            let to = (fget_i32(c.machine(), this, "scroll")? + by).clamp(0, last);
            scroll_to(c, this, to)?;
        }
        _ => {}
    }
    if matches!(id, TOGGLE | SELECTED) {
        let sound = fget_ref(c.machine(), this, "selectionSound")?;
        sound::play(c, sound)?;
    }
    let told = if (SET_CURRENT..=SCROLL_PAGE_LESS).contains(&id) {
        "currentItemChanged"
    } else {
        "selectionChanged"
    };
    notify(c, this, "itemListeners", (told, EVENT), e)?;
    Ok(None)
}

/// `VK_ENTER` starts choosing and then toggles; a key that leads elsewhere ends it.
fn key(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, e) = (recv(a, "HListGroup.processKeyEvent")?, ref_arg(a, 1));
    let Some(key) = pressed(c.machine(), e)? else { return process_key(a, c, s) };
    let choosing = is_on(c, this, "selectionMode")?;
    let (previous, next) = Axis::of(c, this)?.keys();
    let (id, by) = match (key, choosing) {
        (ENTER, false) => (START, 0),
        (ENTER, true) => (TOGGLE, 0),
        (PAGE_UP, true) => (SCROLL_PAGE_LESS, 0),
        (PAGE_DOWN, true) => (SCROLL_PAGE_MORE, 0),
        (k, true) if k == previous => (SET_PREVIOUS, -1),
        (k, true) if k == next => (SET_NEXT, 1),
        _ => return process_key(a, c, s),
    };
    consume(c.machine(), e)?;
    let to = usize::try_from(current(c, this)? + by).ok();
    let item = to.and_then(|i| items(c, this).get(i).copied());
    if let (Some(item), 0) = (item, visible::state(c, this)? & visible::DISABLED) {
        send(c, this, id, item)?;
    }
    Ok(None)
}
