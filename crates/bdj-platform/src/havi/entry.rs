//! `HSinglelineEntry` and `HMultilineEntry`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{bool_field, int_field, ref_field};
use crate::awt::event::{fire, is_consumed, FOCUS_LOST, KEYS, KEY_TYPED};
use crate::gui::queue;
use crate::natutil::{
    alloc, fget_i32, fget_i64, fget_ref, fset, int_arg, recv, ref_arg, set_source,
};
use crate::session::Session;
use crate::table::{field, m, prot, stat, ClassDef, Mixin, Ret};

use super::component::bounds_arg;
use super::event::{new_event, KEY_EVENT, TEXT};
use super::fields::{bad_argument, boxed, is_a, listen, notify, set_ref, unlisten};
use super::look::look_accessors;
use super::navigate::{
    consume, focus_changed, is_on, pressed, process_key, DOWN, ENTER, LEFT, NAVIGABLE, RIGHT, UP,
};
use super::visible::{self, hint, ALL_STATES, FIRST_STATE};
use super::{entrylook, look};

pub const ENTRY: &str = "org/havi/ui/HSinglelineEntry";
const MULTILINE: &str = "org/havi/ui/HMultilineEntry";
const TEXT_EVENT: &str = "(Lorg/havi/ui/event/HTextEvent;)V";
const HKEY_EVENT: &str = "(Lorg/havi/ui/event/HKeyEvent;)V";
const TEXT_LISTENER: &str = "(Lorg/havi/ui/event/HTextListener;)V";
const KEY_LISTENER: &str = "(Lorg/havi/ui/event/HKeyListener;)V";
const FULL: &str = "(Ljava/lang/String;IIIIILjava/awt/Font;Ljava/awt/Color;)V";
const UNPLACED: &str = "(Ljava/lang/String;ILjava/awt/Font;Ljava/awt/Color;)V";
const DEFAULT_LENGTH: i32 = 16;

const NUMERIC: i32 = 1;
const ALPHA: i32 = 2;
const ANY: i32 = 4;
const CUSTOMIZED: i32 = 8;

const START: i32 = TEXT;
const CHANGE: i32 = TEXT + 1;
const END: i32 = TEXT + 3;
const NEXT_CHAR: i32 = TEXT + 4;
const NEXT_LINE: i32 = TEXT + 5;
const PREV_CHAR: i32 = TEXT + 6;
const PREV_LINE: i32 = TEXT + 7;

const BACK_SPACE: i32 = 8;
const DELETE: i32 = 127;

static ENTRY_LOOK: Mixin = look_accessors!(ENTRY, "org/havi/ui/HSinglelineEntryLook");

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class(ENTRY, visible::VISIBLE)
        .implements(&["org/havi/ui/HTextValue"])
        .with(&[&ENTRY_LOOK, &NAVIGABLE])
        .fields(&[
            field("caret", "I"),
            field("maxChars", "I"),
            field("inputType", "I"),
            field("validInput", "[C"),
            field("echoChar", "I"),
            field("editMode", "Z"),
            field("hKeyListeners", "[Ljava/lang/Object;"),
            field("hTextListeners", "[Ljava/lang/Object;"),
        ])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, ENTRY, ARGS)),
            m("<init>", FULL, |a, c, s| init(a, c, s, ENTRY, FULL_ARGS)),
            m("<init>", "(IIIII)V", |a, c, s| init(a, c, s, ENTRY, PLACED_ARGS)),
            m("<init>", UNPLACED, |a, c, s| init(a, c, s, ENTRY, TEXT_ARGS)),
            m("<init>", "(I)V", |a, c, s| init(a, c, s, ENTRY, LENGTH_ARGS)),
            m("setTextContent", "(Ljava/lang/String;I)V", |a, c, _| {
                let this = recv(a, "HSinglelineEntry.setTextContent")?;
                let text = if ref_arg(a, 1).is_null() { Vec::new() } else { units(c, ref_arg(a, 1))? };
                store(c, this, &text, text.len())?;
                Ok(None)
            }),
            m("getTextContent", "(I)Ljava/lang/String;", |a, c, _| {
                let this = recv(a, "HSinglelineEntry.getTextContent")?;
                Ok(Some(Value::Ref(visible::content(c, this, FIRST_STATE)?)))
            }),
            m("getCaretCharPosition", "()I", |a, c, _| int_field(a, c, "caret")),
            m("setCaretCharPosition", "(I)I", |a, c, _| {
                let at = put_caret(c, recv(a, "setCaretCharPosition")?, int_arg(a, 1))?;
                Ok(Some(Value::Int(at)))
            }),
            m("setType", "(I)V", |a, c, _| {
                if !(1..16).contains(&int_arg(a, 1)) {
                    return Err(bad_argument(format!("input type {}", int_arg(a, 1))));
                }
                fset(c.machine(), recv(a, "setType")?, "inputType", "I", Value::Int(int_arg(a, 1)))?;
                Ok(None)
            }),
            m("getType", "()I", |a, c, _| int_field(a, c, "inputType")),
            m("setValidInput", "([C)V", |a, c, _| set_ref(a, c, "validInput", "[C")),
            m("getValidInput", "()[C", |a, c, _| ref_field(a, c, "validInput")),
            m("echoCharIsSet", "()Z", |a, c, _| {
                let echo = fget_i32(c.machine(), recv(a, "echoCharIsSet")?, "echoChar")?;
                Ok(Some(Value::Int((echo != 0) as i32)))
            }),
            m("getEchoChar", "()C", |a, c, _| int_field(a, c, "echoChar")),
            m("setEchoChar", "(C)V", |a, c, _| {
                let this = recv(a, "setEchoChar")?;
                let old = fget_i32(c.machine(), this, "echoChar")?;
                fset(c.machine(), this, "echoChar", "I", Value::Int(int_arg(a, 1)))?;
                visible::changed_int(c, this, hint::ECHO, old)?;
                Ok(None)
            }),
            m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| visible::set_look(a, c, s, entrylook::LOOK)),
            m("insertChar", "(C)Z", |a, c, _| {
                let done = insert(c, recv(a, "insertChar")?, int_arg(a, 1) as u16)?;
                Ok(Some(Value::Int(done as i32)))
            }),
            m("deletePreviousChar", "()Z", |a, c, _| {
                let done = delete(c, recv(a, "deletePreviousChar")?, true)?;
                Ok(Some(Value::Int(done as i32)))
            }),
            m("deleteNextChar", "()Z", |a, c, _| {
                let done = delete(c, recv(a, "deleteNextChar")?, false)?;
                Ok(Some(Value::Int(done as i32)))
            }),
            m("caretNextCharacter", "()V", |a, c, _| step(c, recv(a, "caretNextCharacter")?, 1)),
            m("caretPreviousCharacter", "()V", |a, c, _| step(c, recv(a, "caretPreviousCharacter")?, -1)),
            m("setMaxChars", "(I)V", |a, c, _| {
                let this = recv(a, "setMaxChars")?;
                let most = int_arg(a, 1).max(0);
                fset(c.machine(), this, "maxChars", "I", Value::Int(most))?;
                let text = text(c, this)?;
                if text.len() > most as usize {
                    let caret = caret(c, this)?;
                    store(c, this, &text, caret)?;
                }
                Ok(None)
            }),
            m("getMaxChars", "()I", |a, c, _| int_field(a, c, "maxChars")),
            m("addHKeyListener", KEY_LISTENER, |a, c, _| listen(a, c, "hKeyListeners")),
            m("removeHKeyListener", KEY_LISTENER, |a, c, _| unlisten(a, c, "hKeyListeners")),
            m("addHTextListener", TEXT_LISTENER, |a, c, _| listen(a, c, "hTextListeners")),
            m("removeHTextListener", TEXT_LISTENER, |a, c, _| unlisten(a, c, "hTextListeners")),
            m("getEditMode", "()Z", |a, c, _| bool_field(a, c, "editMode")),
            m("setEditMode", "(Z)V", |a, c, _| {
                let this = recv(a, "setEditMode")?;
                let old = is_on(c, this, "editMode")?;
                let on = int_arg(a, 1) != 0;
                if old != on {
                    fset(c.machine(), this, "editMode", "Z", Value::Int(on as i32))?;
                    visible::changed_int(c, this, hint::EDIT_MODE, old as i32)?;
                }
                Ok(None)
            }),
            m("processHTextEvent", TEXT_EVENT, process_text),
            m("processHKeyEvent", HKEY_EVENT, process_hkey),
            m("processHFocusEvent", "(Lorg/havi/ui/event/HFocusEvent;)V", |a, c, _| {
                let (this, e) = (recv(a, "processHFocusEvent")?, ref_arg(a, 1));
                if fget_i32(c.machine(), e, "id")? == FOCUS_LOST {
                    leave(c, this)?;
                }
                focus_changed(c, this, e)?;
                Ok(None)
            }),
            prot("processKeyEvent", "(Ljava/awt/event/KeyEvent;)V", |a, c, s| {
                let (this, e) = (recv(a, "processKeyEvent")?, ref_arg(a, 1));
                let h = as_hkey(c, this, e)?;
                queue::call_void(c.machine(), this, "processHKeyEvent", HKEY_EVENT, &[Value::Ref(h)])?;
                if is_consumed(c.machine(), h) {
                    consume(c.machine(), e)?;
                    return Ok(None);
                }
                process_key(a, c, s)
            }),
        ]),
    ClassDef::class(MULTILINE, ENTRY).methods(&[
        m("<init>", "()V", |a, c, s| init(a, c, s, MULTILINE, ARGS)),
        m("<init>", FULL, |a, c, s| init(a, c, s, MULTILINE, FULL_ARGS)),
        m("<init>", "(IIIII)V", |a, c, s| init(a, c, s, MULTILINE, PLACED_ARGS)),
        m("<init>", UNPLACED, |a, c, s| init(a, c, s, MULTILINE, TEXT_ARGS)),
        m("<init>", "(I)V", |a, c, s| init(a, c, s, MULTILINE, LENGTH_ARGS)),
        stat("setDefaultLook", "(Lorg/havi/ui/HMultilineEntryLook;)V", |a, c, s| {
            look::set_default_look(c, s, MULTILINE, ref_arg(a, 0))
        }),
        stat("getDefaultLook", "()Lorg/havi/ui/HSinglelineEntryLook;", |_, c, s| {
            Ok(Some(Value::Ref(look::default_look(c, s, MULTILINE, entrylook::MULTILINE)?)))
        }),
        m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| {
            visible::set_look(a, c, s, entrylook::MULTILINE)
        }),
        m("caretNextLine", "()V", |a, c, _| {
            step_line(c, recv(a, "caretNextLine")?, "getCaretPositionNextLine")
        }),
        m("caretPreviousLine", "()V", |a, c, _| {
            step_line(c, recv(a, "caretPreviousLine")?, "getCaretPositionPreviousLine")
        }),
    ]),
];

/// Which constructor arguments are present, by index.
#[derive(Clone, Copy)]
struct Args {
    text: Option<usize>,
    bounds: Option<usize>,
    length: Option<usize>,
    style: Option<usize>,
}

const ARGS: Args = Args { text: None, bounds: None, length: None, style: None };
const FULL_ARGS: Args = Args { text: Some(1), bounds: Some(2), length: Some(6), style: Some(7) };
const PLACED_ARGS: Args = Args { bounds: Some(1), length: Some(5), ..ARGS };
const TEXT_ARGS: Args = Args { text: Some(1), length: Some(2), style: Some(3), ..ARGS };
const LENGTH_ARGS: Args = Args { length: Some(1), ..ARGS };

fn init(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, class: &'static str, args: Args) -> Ret {
    let this = recv(a, "HSinglelineEntry.<init>")?;
    let built_in = if class == ENTRY { entrylook::LOOK } else { entrylook::MULTILINE };
    let look = look::default_look(c, s, class, built_in)?;
    visible::init(c, this, look, args.bounds.map_or([0; 4], |i| bounds_arg(a, i)))?;
    let most = args.length.map_or(DEFAULT_LENGTH, |i| int_arg(a, i).max(0));
    fset(c.machine(), this, "maxChars", "I", Value::Int(most))?;
    fset(c.machine(), this, "inputType", "I", Value::Int(ANY))?;
    if let Some(i) = args.style {
        fset(c.machine(), this, "font", "Ljava/awt/Font;", Value::Ref(ref_arg(a, i)))?;
        fset(c.machine(), this, "foreground", "Ljava/awt/Color;", Value::Ref(ref_arg(a, i + 1)))?;
    }
    let given = args.text.map_or(JRef::NULL, |i| ref_arg(a, i));
    let text = if given.is_null() { Vec::new() } else { units(c, given)? };
    store(c, this, &text, text.len())?;
    Ok(None)
}

fn units(c: &mut NativeCtx<'_>, s: JRef) -> Result<Vec<u16>, JavaFault> {
    Ok(c.machine().str_units_of(s)?.to_vec())
}

pub fn text(c: &mut NativeCtx<'_>, this: JRef) -> Result<Vec<u16>, JavaFault> {
    let s = visible::content(c, this, FIRST_STATE)?;
    if s.is_null() { Ok(Vec::new()) } else { units(c, s) }
}

pub fn caret(c: &mut NativeCtx<'_>, this: JRef) -> Result<usize, JavaFault> {
    Ok(fget_i32(c.machine(), this, "caret")?.max(0) as usize)
}

fn store(
    c: &mut NativeCtx<'_>,
    this: JRef,
    text: &[u16],
    caret: usize,
) -> Result<(), JavaFault> {
    let most = fget_i32(c.machine(), this, "maxChars")?.max(0) as usize;
    let text = &text[..text.len().min(most)];
    let s = c.new_string(&String::from_utf16_lossy(text))?;
    let caret = caret.min(text.len()) as i32;
    fset(c.machine(), this, "caret", "I", Value::Int(caret))?;
    visible::set_content(c, this, s, ALL_STATES, hint::TEXT_VALUE)
}

fn put_caret(c: &mut NativeCtx<'_>, this: JRef, to: i32) -> Result<i32, JavaFault> {
    let last = text(c, this)?.len() as i32;
    let old = fget_i32(c.machine(), this, "caret")?;
    let to = to.clamp(0, last);
    if to != old {
        fset(c.machine(), this, "caret", "I", Value::Int(to))?;
        let old = boxed(c, old)?;
        visible::changed(c, this, hint::CARET, old)?;
    }
    Ok(to)
}

fn step(c: &mut NativeCtx<'_>, this: JRef, by: i32) -> Ret {
    let at = fget_i32(c.machine(), this, "caret")?;
    put_caret(c, this, at + by)?;
    Ok(None)
}

fn step_line(c: &mut NativeCtx<'_>, this: JRef, method: &str) -> Ret {
    let look = fget_ref(c.machine(), this, "look")?;
    if is_a(c, look, entrylook::MULTILINE)? {
        let to = c.call_method(look, method, "(Lorg/havi/ui/HVisible;)I", &[Value::Ref(this)])?;
        put_caret(c, this, int_arg(&[to], 0))?;
    }
    Ok(None)
}

fn insert(c: &mut NativeCtx<'_>, this: JRef, ch: u16) -> Result<bool, JavaFault> {
    let mut text = text(c, this)?;
    if text.len() >= fget_i32(c.machine(), this, "maxChars")?.max(0) as usize {
        return Ok(false);
    }
    let at = caret(c, this)?.min(text.len());
    text.insert(at, ch);
    store(c, this, &text, at + 1)?;
    Ok(true)
}

fn delete(c: &mut NativeCtx<'_>, this: JRef, before: bool) -> Result<bool, JavaFault> {
    let mut text = text(c, this)?;
    let caret = caret(c, this)?;
    let Some(at) = caret.checked_sub(before as usize).filter(|i| *i < text.len()) else {
        return Ok(false);
    };
    text.remove(at);
    store(c, this, &text, at)?;
    Ok(true)
}

/// Whether the entry's input type lets a typed character in.
fn accepts(c: &mut NativeCtx<'_>, this: JRef, ch: u16) -> Result<bool, JavaFault> {
    let kind = fget_i32(c.machine(), this, "inputType")?;
    let Some(typed) = char::from_u32(u32::from(ch)).filter(|t| !t.is_control() && ch != 0xFFFF) else {
        return Ok(false);
    };
    if kind & ANY != 0
        || kind & NUMERIC != 0 && typed.is_ascii_digit()
        || kind & ALPHA != 0 && typed.is_alphabetic()
    {
        return Ok(true);
    }
    let valid = fget_ref(c.machine(), this, "validInput")?;
    if kind & CUSTOMIZED == 0 || valid.is_null() {
        return Ok(false);
    }
    let len = c.machine().arr_len_of(valid)? as i32;
    Ok(c.machine().prim_words(valid, 0, len)?.into_iter().any(|w| w as u16 == ch))
}

/// End the mode ENTER starts, if it is on.
pub fn leave(c: &mut NativeCtx<'_>, this: JRef) -> Result<(), JavaFault> {
    if is_on(c, this, "editMode")? { send(c, this, END) } else { Ok(()) }
}

fn send(c: &mut NativeCtx<'_>, this: JRef, id: i32) -> Result<(), JavaFault> {
    let e = new_event(c, "org/havi/ui/event/HTextEvent", this, id)?;
    queue::call_void(c.machine(), this, "processHTextEvent", TEXT_EVENT, &[Value::Ref(e)])
}

fn process_text(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, e) = (recv(a, "processHTextEvent")?, ref_arg(a, 1));
    let id = fget_i32(c.machine(), e, "id")?;
    let (method, args): (&str, &[Value]) = match id {
        START => ("setEditMode", &[Value::Int(1)]),
        END => ("setEditMode", &[Value::Int(0)]),
        NEXT_CHAR => ("caretNextCharacter", &[]),
        PREV_CHAR => ("caretPreviousCharacter", &[]),
        NEXT_LINE => ("caretNextLine", &[]),
        PREV_LINE => ("caretPreviousLine", &[]),
        _ => ("", &[]),
    };
    let by_line = matches!(id, NEXT_LINE | PREV_LINE);
    if !method.is_empty() && (!by_line || is_a(c, this, MULTILINE)?) {
        let desc = if args.is_empty() { "()V" } else { "(Z)V" };
        queue::call_void(c.machine(), this, method, desc, args)?;
    }
    let told = if matches!(id, START | CHANGE | END) { "textChanged" } else { "caretMoved" };
    notify(c, this, "hTextListeners", (told, TEXT_EVENT), e)?;
    Ok(None)
}

fn as_hkey(c: &mut NativeCtx<'_>, this: JRef, e: JRef) -> Result<JRef, JavaFault> {
    if is_a(c, e, KEY_EVENT)? {
        return Ok(e);
    }
    let h = alloc(c.machine(), KEY_EVENT)?;
    let when = fget_i64(c.machine(), e, "when")?;
    fset(c.machine(), h, "when", "J", Value::Long(when))?;
    for name in ["id", "modifiers", "keyCode", "keyChar"] {
        let v = fget_i32(c.machine(), e, name)?;
        fset(c.machine(), h, name, "I", Value::Int(v))?;
    }
    set_source(c.machine(), h, this)?;
    if is_consumed(c.machine(), e) {
        consume(c.machine(), h)?;
    }
    Ok(h)
}

/// While editing every key belongs to the entry; otherwise only `VK_ENTER` does.
fn process_hkey(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, e) = (recv(a, "processHKeyEvent")?, ref_arg(a, 1));
    fire(a, c, "hKeyListeners", KEYS)?;
    if is_consumed(c.machine(), e) {
        return Ok(None);
    }
    let key = pressed(c.machine(), e)?;
    if !is_on(c, this, "editMode")? {
        if key == Some(ENTER) && visible::state(c, this)? & visible::DISABLED == 0 {
            send(c, this, START)?;
            consume(c.machine(), e)?;
        }
        return Ok(None);
    }
    consume(c.machine(), e)?;
    let multiline = is_a(c, this, MULTILINE)?;
    match key {
        Some(ENTER) => send(c, this, END)?,
        Some(LEFT) => send(c, this, PREV_CHAR)?,
        Some(RIGHT) => send(c, this, NEXT_CHAR)?,
        Some(UP) if multiline => send(c, this, PREV_LINE)?,
        Some(DOWN) if multiline => send(c, this, NEXT_LINE)?,
        Some(UP | DOWN) => {
            send(c, this, END)?;
            fset(c.machine(), e, "consumed", "Z", Value::Int(0))?;
        }
        Some(code @ (BACK_SPACE | DELETE)) => {
            let method = if code == DELETE { "deleteNextChar" } else { "deletePreviousChar" };
            if c.call_method(this, method, "()Z", &[])? == Value::Int(1) {
                send(c, this, CHANGE)?;
            }
        }
        _ if fget_i32(c.machine(), e, "id")? == KEY_TYPED => {
            let ch = fget_i32(c.machine(), e, "keyChar")? as u16;
            let typed = accepts(c, this, ch)?
                && c.call_method(this, "insertChar", "(C)Z", &[Value::Int(ch.into())])? == Value::Int(1);
            if typed {
                send(c, this, CHANGE)?;
            }
        }
        _ => {}
    }
    Ok(None)
}
