//! Key sets, key descriptions and input device capabilities.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::color::new_color;
use crate::awt::component::{int_field, ref_field};
use crate::awt::list;
use crate::natutil::{alloc, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, int, m, nop, one, prot, stat, ClassDef, Ret};

const REPRESENTATION_CLASS: &str = "org/havi/ui/event/HEventRepresentation";
const STRING: &str = "Ljava/lang/String;";
const COLOR: &str = "Ljava/awt/Color;";
const IMAGE: &str = "Ljava/awt/Image;";

const NUMERIC: &[i32] = &[48, 49, 50, 51, 52, 53, 54, 55, 56, 57];
const COLOURED: &[i32] = &[403, 404, 405, 406];
const ARROWS: &[i32] = &[37, 39, 38, 40];

pub const GROUP: ClassDef = ClassDef::class("org/havi/ui/event/HEventGroup", "java/lang/Object")
    .fields(&[field("keys", "[I")])
    .methods(&[
        m("<init>", "()V", |a, c, _| {
            store(c.machine(), recv(a, "HEventGroup.<init>")?, &[])?;
            Ok(None)
        }),
        m("addKey", "(I)V", |a, c, _| add(a, c, &[int_arg(a, 1)])),
        m("removeKey", "(I)V", |a, c, _| remove(a, c, &[int_arg(a, 1)])),
        m("addAllNumericKeys", "()V", |a, c, _| add(a, c, NUMERIC)),
        m("addAllColourKeys", "()V", |a, c, _| add(a, c, COLOURED)),
        m("addAllArrowKeys", "()V", |a, c, _| add(a, c, ARROWS)),
        m("removeAllNumericKeys", "()V", |a, c, _| remove(a, c, NUMERIC)),
        m("removeAllColourKeys", "()V", |a, c, _| remove(a, c, COLOURED)),
        m("removeAllArrowKeys", "()V", |a, c, _| remove(a, c, ARROWS)),
        m("getKeyEvents", "()[I", |a, c, _| {
            let keys = keys(c.machine(), recv(a, "HEventGroup.getKeyEvents")?)?;
            Ok(Some(Value::Ref(list::new_int_array(c.machine(), &keys)?)))
        }),
    ]);

pub const REPRESENTATION: ClassDef = ClassDef::class(REPRESENTATION_CLASS, "java/lang/Object")
    .fields(&[
        int("ER_TYPE_NOT_SUPPORTED", 0),
        int("ER_TYPE_STRING", 1),
        int("ER_TYPE_COLOR", 2),
        int("ER_TYPE_SYMBOL", 4),
        field("text", STRING),
        field("color", COLOR),
        field("symbol", IMAGE),
        field("type", "I"),
    ])
    .methods(&[
        prot("<init>", "(Ljava/lang/String;Ljava/awt/Color;Ljava/awt/Image;)V", |a, c, _| {
            let this = recv(a, "HEventRepresentation.<init>")?;
            describe(c.machine(), this, [ref_arg(a, 1), ref_arg(a, 2), ref_arg(a, 3)])?;
            Ok(None)
        }),
        m("isSupported", "()Z", |a, c, _| {
            let kind = fget_i32(c.machine(), recv(a, "isSupported")?, "type")?;
            Ok(Some(Value::Int((kind != 0) as i32)))
        }),
        prot("setType", "(I)V", |a, c, _| super::fields::set_int(a, c, "type")),
        m("getType", "()I", |a, c, _| int_field(a, c, "type")),
        prot("setString", "(Ljava/lang/String;)V", |a, c, _| part(a, c, "text", STRING, 1)),
        m("getString", "()Ljava/lang/String;", |a, c, _| ref_field(a, c, "text")),
        prot("setColor", "(Ljava/awt/Color;)V", |a, c, _| part(a, c, "color", COLOR, 2)),
        m("getColor", "()Ljava/awt/Color;", |a, c, _| ref_field(a, c, "color")),
        prot("setSymbol", "(Ljava/awt/Image;)V", |a, c, _| part(a, c, "symbol", IMAGE, 4)),
        m("getSymbol", "()Ljava/awt/Image;", |a, c, _| ref_field(a, c, "symbol")),
    ]);

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class("org/havi/ui/event/HKeyCapabilities", "java/lang/Object").methods(&[
        prot("<init>", "()V", nop),
        stat("getInputDeviceSupported", "()Z", one),
        stat("isSupported", "(I)Z", |a, _, _| {
            Ok(Some(Value::Int(is_keyboard_key(int_arg(a, 0)) as i32)))
        }),
    ]),
    ClassDef::class("org/havi/ui/event/HRcCapabilities", "org/havi/ui/event/HKeyCapabilities").methods(&[
        prot("<init>", "()V", nop),
        stat("getInputDeviceSupported", "()Z", one),
        stat("isSupported", "(I)Z", |a, _, _| {
            Ok(Some(Value::Int(rc_name(int_arg(a, 0)).is_some() as i32)))
        }),
        stat("getRepresentation", "(I)Lorg/havi/ui/event/HEventRepresentation;", representation),
    ]),
];

fn keys(machine: &mut Machine, group: JRef) -> Result<Vec<i32>, JavaFault> {
    let arr = fget_ref(machine, group, "keys")?;
    let len = machine.arr_len_of(arr)? as i32;
    list::read_ints(machine, arr, 0, len)
}

fn store(machine: &mut Machine, group: JRef, keys: &[i32]) -> Result<(), JavaFault> {
    let arr = list::new_int_array(machine, keys)?;
    fset(machine, group, "keys", "[I", Value::Ref(arr))
}

fn add(a: &[Value], c: &mut NativeCtx<'_>, more: &[i32]) -> Ret {
    let this = recv(a, "HEventGroup.add")?;
    let mut all = keys(c.machine(), this)?;
    all.extend(more);
    store(c.machine(), this, &all)?;
    Ok(None)
}

fn remove(a: &[Value], c: &mut NativeCtx<'_>, gone: &[i32]) -> Ret {
    let this = recv(a, "HEventGroup.remove")?;
    let mut all = keys(c.machine(), this)?;
    for g in gone {
        if let Some(i) = all.iter().position(|k| k == g) {
            all.remove(i);
        }
    }
    store(c.machine(), this, &all)?;
    Ok(None)
}

fn describe(
    machine: &mut Machine,
    this: JRef,
    [text, color, symbol]: [JRef; 3],
) -> Result<(), JavaFault> {
    let mut kind = 0;
    for (name, desc, v, bit) in
        [("text", STRING, text, 1), ("color", COLOR, color, 2), ("symbol", IMAGE, symbol, 4)]
    {
        fset(machine, this, name, desc, Value::Ref(v))?;
        if !v.is_null() {
            kind |= bit;
        }
    }
    fset(machine, this, "type", "I", Value::Int(kind))
}

fn part(a: &[Value], c: &mut NativeCtx<'_>, name: &str, desc: &str, bit: i32) -> Ret {
    let (this, v) = (recv(a, name)?, ref_arg(a, 1));
    let machine = c.machine();
    let kind = fget_i32(machine, this, "type")?;
    let kind = if v.is_null() { kind & !bit } else { kind | bit };
    fset(machine, this, name, desc, Value::Ref(v))?;
    fset(machine, this, "type", "I", Value::Int(kind))?;
    Ok(None)
}

fn is_keyboard_key(code: i32) -> bool {
    use crate::awt::keycodes::KEY_FIELDS;
    rc_name(code).is_some()
        || (code != 0 && KEY_FIELDS.iter().any(|f| f.int_constant("VK_") == Some(code)))
}

fn rc_name(code: i32) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    const RC: [&str; 63] = [
        "Red", "Green", "Yellow", "Blue", "Colour 4", "Colour 5", "Power", "Dimmer", "Wink",
        "Rewind", "Stop", "Eject", "Play", "Record", "Fast forward", "Play faster", "Play slower",
        "Normal speed", "Record speed", "Go to start", "Go to end", "Previous track", "Next track",
        "Random", "Channel up", "Channel down", "Store favourite 1", "Store favourite 2",
        "Store favourite 3", "Store favourite 4", "Recall favourite 1", "Recall favourite 2",
        "Recall favourite 3", "Recall favourite 4", "Clear favourite 1", "Clear favourite 2",
        "Clear favourite 3", "Clear favourite 4", "Scan channels", "Picture in picture",
        "Split screen", "Swap displays", "Screen mode", "Video mode", "Volume up", "Volume down",
        "Mute", "Surround mode", "Balance right", "Balance left", "Fader front", "Fader rear",
        "Bass up", "Bass down", "Info", "Guide", "Teletext", "Subtitle", "Pop-up menu",
        "Still off", "Secondary audio", "Secondary video", "Text subtitles",
    ];
    match code {
        10 => Some("Enter"),
        37 => Some("Left"),
        38 => Some("Up"),
        39 => Some("Right"),
        40 => Some("Down"),
        48..=57 => Some(DIGITS[(code - 48) as usize]),
        403..=465 => Some(RC[(code - 403) as usize]),
        _ => None,
    }
}

fn representation(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let code = int_arg(a, 0);
    let Some(name) = rc_name(code) else {
        return Ok(Some(Value::Ref(JRef::NULL)));
    };
    let text = c.new_string(name)?;
    let colour = match code {
        403 => new_color(c.machine(), 0xFFFF_0000u32 as i32)?,
        404 => new_color(c.machine(), 0xFF00_FF00u32 as i32)?,
        405 => new_color(c.machine(), 0xFFFF_FF00u32 as i32)?,
        406 => new_color(c.machine(), 0xFF00_00FFu32 as i32)?,
        _ => JRef::NULL,
    };
    let o = alloc(c.machine(), REPRESENTATION_CLASS)?;
    describe(c.machine(), o, [text, colour, JRef::NULL])?;
    Ok(Some(Value::Ref(o)))
}
