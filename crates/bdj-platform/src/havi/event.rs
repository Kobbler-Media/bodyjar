//! `org.havi.ui.event`: events, listeners and the ids that route them to components.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{int_field, ref_field};
use crate::awt::event::{self, init_action, init_basic, init_key, ACTION_PERFORMED};
use crate::natutil::{alloc, fget_i32, fset, int_arg, recv, ref_arg, set_source};
use crate::session::Session;
use crate::table::{abst, field, int, m, zero, ClassDef, Ret};

const AWT_EVENT: &str = "java/awt/AWTEvent";
const EVENT_OBJECT: &str = "java/util/EventObject";
const LISTENER: &[&str] = &["java/util/EventListener"];
const FROM_SOURCE: &str = "(Ljava/lang/Object;)V";
pub const FOCUS_EVENT: &str = "org/havi/ui/event/HFocusEvent";
pub const KEY_EVENT: &str = "org/havi/ui/event/HKeyEvent";
const ACTION_EVENT: &str = "org/havi/ui/event/HActionEvent";

/// `HAdjustmentEvent.ADJUST_START_CHANGE`; the other ids follow in declaration order.
pub const ADJUST: i32 = 2000;
/// `HItemEvent.ITEM_START_CHANGE`.
pub const ITEM: i32 = 2006;
/// `HTextEvent.TEXT_START_CHANGE`.
pub const TEXT: i32 = 2019;
pub const FOCUS_TRANSFER: i32 = 2029;

pub static CLASSES: [ClassDef; 24] = [
    ClassDef::class(ACTION_EVENT, "java/awt/event/ActionEvent").methods(&[
        m("<init>", "(Lorg/havi/ui/HActionInputPreferred;ILjava/lang/String;)V", init_action),
    ]),
    ClassDef::class("org/havi/ui/event/HAdjustmentEvent", AWT_EVENT)
        .fields(&[
            int("ADJUST_FIRST", 2000),
            int("ADJUST_LAST", 2005),
            int("ADJUST_START_CHANGE", 2000),
            int("ADJUST_LESS", 2001),
            int("ADJUST_MORE", 2002),
            int("ADJUST_PAGE_LESS", 2003),
            int("ADJUST_PAGE_MORE", 2004),
            int("ADJUST_END_CHANGE", 2005),
        ])
        .methods(&[m("<init>", "(Lorg/havi/ui/HAdjustmentInputPreferred;I)V", init_basic)]),
    ClassDef::class("org/havi/ui/event/HItemEvent", AWT_EVENT)
        .fields(&[
            int("ITEM_FIRST", 2006),
            int("ITEM_START_CHANGE", 2006),
            int("ITEM_TOGGLE_SELECTED", 2007),
            int("ITEM_SELECTED", 2008),
            int("ITEM_CLEARED", 2009),
            int("ITEM_SELECTION_CLEARED", 2010),
            int("ITEM_SET_CURRENT", 2011),
            int("ITEM_SET_PREVIOUS", 2012),
            int("ITEM_SET_NEXT", 2013),
            int("SCROLL_MORE", 2014),
            int("SCROLL_LESS", 2015),
            int("SCROLL_PAGE_MORE", 2016),
            int("SCROLL_PAGE_LESS", 2017),
            int("ITEM_END_CHANGE", 2018),
            int("ITEM_LAST", 2018),
            field("item", "Ljava/lang/Object;"),
        ])
        .methods(&[
            m("<init>", "(Lorg/havi/ui/HSelectionInputPreferred;ILjava/lang/Object;)V", |a, c, s| {
                let this = recv(a, "HItemEvent.<init>")?;
                fset(c.machine(), this, "item", "Ljava/lang/Object;", Value::Ref(ref_arg(a, 3)))?;
                init_basic(a, c, s)
            }),
            m("getItem", "()Ljava/lang/Object;", |a, c, _| ref_field(a, c, "item")),
        ]),
    ClassDef::class("org/havi/ui/event/HTextEvent", AWT_EVENT)
        .fields(&[
            int("TEXT_FIRST", 2019),
            int("TEXT_LAST", 2028),
            int("TEXT_START_CHANGE", 2019),
            int("TEXT_CHANGE", 2020),
            int("TEXT_CARET_CHANGE", 2021),
            int("TEXT_END_CHANGE", 2022),
            int("CARET_NEXT_CHAR", 2023),
            int("CARET_NEXT_LINE", 2024),
            int("CARET_PREV_CHAR", 2025),
            int("CARET_PREV_LINE", 2026),
            int("CARET_NEXT_PAGE", 2027),
            int("CARET_PREV_PAGE", 2028),
        ])
        .methods(&[m("<init>", "(Lorg/havi/ui/HKeyboardInputPreferred;I)V", init_basic)]),
    ClassDef::class(FOCUS_EVENT, "java/awt/event/FocusEvent")
        .fields(&[
            int("HFOCUS_FIRST", 2029),
            int("FOCUS_TRANSFER", 2029),
            int("HFOCUS_LAST", 2029),
            int("NO_TRANSFER_ID", -1),
            field("transfer", "I"),
        ])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;I)V", |a, c, s| init_focus(a, c, s, -1)),
            m("<init>", "(Ljava/awt/Component;II)V", |a, c, s| init_focus(a, c, s, int_arg(a, 3))),
            m("isTemporary", "()Z", zero),
            m("getTransferId", "()I", |a, c, _| {
                let this = recv(a, "HFocusEvent.getTransferId")?;
                if fget_i32(c.machine(), this, "id")? != FOCUS_TRANSFER {
                    return Ok(Some(Value::Int(-1)));
                }
                int_field(a, c, "transfer")
            }),
        ]),
    ClassDef::class("org/havi/ui/event/HRcEvent", event::KEY_EVENT)
        .fields(&[
            int("RC_FIRST", 400),
            int("VK_COLORED_KEY_0", 403),
            int("VK_COLORED_KEY_1", 404),
            int("VK_COLORED_KEY_2", 405),
            int("VK_COLORED_KEY_3", 406),
            int("VK_COLORED_KEY_4", 407),
            int("VK_COLORED_KEY_5", 408),
            int("VK_POWER", 409),
            int("VK_DIMMER", 410),
            int("VK_WINK", 411),
            int("VK_REWIND", 412),
            int("VK_STOP", 413),
            int("VK_EJECT_TOGGLE", 414),
            int("VK_PLAY", 415),
            int("VK_RECORD", 416),
            int("VK_FAST_FWD", 417),
            int("VK_PLAY_SPEED_UP", 418),
            int("VK_PLAY_SPEED_DOWN", 419),
            int("VK_PLAY_SPEED_RESET", 420),
            int("VK_RECORD_SPEED_NEXT", 421),
            int("VK_GO_TO_START", 422),
            int("VK_GO_TO_END", 423),
            int("VK_TRACK_PREV", 424),
            int("VK_TRACK_NEXT", 425),
            int("VK_RANDOM_TOGGLE", 426),
            int("VK_CHANNEL_UP", 427),
            int("VK_CHANNEL_DOWN", 428),
            int("VK_STORE_FAVORITE_0", 429),
            int("VK_STORE_FAVORITE_1", 430),
            int("VK_STORE_FAVORITE_2", 431),
            int("VK_STORE_FAVORITE_3", 432),
            int("VK_RECALL_FAVORITE_0", 433),
            int("VK_RECALL_FAVORITE_1", 434),
            int("VK_RECALL_FAVORITE_2", 435),
            int("VK_RECALL_FAVORITE_3", 436),
            int("VK_CLEAR_FAVORITE_0", 437),
            int("VK_CLEAR_FAVORITE_1", 438),
            int("VK_CLEAR_FAVORITE_2", 439),
            int("VK_CLEAR_FAVORITE_3", 440),
            int("VK_SCAN_CHANNELS_TOGGLE", 441),
            int("VK_PINP_TOGGLE", 442),
            int("VK_SPLIT_SCREEN_TOGGLE", 443),
            int("VK_DISPLAY_SWAP", 444),
            int("VK_SCREEN_MODE_NEXT", 445),
            int("VK_VIDEO_MODE_NEXT", 446),
            int("VK_VOLUME_UP", 447),
            int("VK_VOLUME_DOWN", 448),
            int("VK_MUTE", 449),
            int("VK_SURROUND_MODE_NEXT", 450),
            int("VK_BALANCE_RIGHT", 451),
            int("VK_BALANCE_LEFT", 452),
            int("VK_FADER_FRONT", 453),
            int("VK_FADER_REAR", 454),
            int("VK_BASS_BOOST_UP", 455),
            int("VK_BASS_BOOST_DOWN", 456),
            int("VK_INFO", 457),
            int("VK_GUIDE", 458),
            int("VK_TELETEXT", 459),
            int("VK_SUBTITLE", 460),
            int("RC_LAST", 460),
        ])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;IJII)V", init_key),
            m("<init>", "(Ljava/awt/Component;IJIIC)V", init_key),
        ]),
    ClassDef::class(KEY_EVENT, "org/havi/ui/event/HRcEvent").methods(&[
        m("<init>", "(Ljava/awt/Component;IJII)V", init_key),
        m("<init>", "(Ljava/awt/Component;IJIIC)V", init_key),
    ]),
    ClassDef::class("org/havi/ui/event/HBackgroundImageEvent", EVENT_OBJECT)
        .fields(&[
            int("BACKGROUNDIMAGE_FIRST", 1),
            int("BACKGROUNDIMAGE_LOADED", 1),
            int("BACKGROUNDIMAGE_FILE_NOT_FOUND", 2),
            int("BACKGROUNDIMAGE_IOERROR", 3),
            int("BACKGROUNDIMAGE_INVALID", 4),
            int("BACKGROUNDIMAGE_LAST", 4),
            field("id", "I"),
        ])
        .methods(&[
            m("<init>", "(Ljava/lang/Object;I)V", |a, c, s| {
                let this = recv(a, "HBackgroundImageEvent.<init>")?;
                fset(c.machine(), this, "id", "I", Value::Int(int_arg(a, 2)))?;
                init_source(a, c, s)
            }),
            m("getID", "()I", |a, c, _| int_field(a, c, "id")),
        ]),
    ClassDef::class("org/havi/ui/event/HScreenConfigurationEvent", EVENT_OBJECT)
        .methods(&[m("<init>", FROM_SOURCE, init_source)]),
    ClassDef::class("org/havi/ui/event/HScreenLocationModifiedEvent", EVENT_OBJECT)
        .methods(&[m("<init>", FROM_SOURCE, init_source)]),
    ClassDef::class("org/havi/ui/event/HScreenDeviceReservedEvent", "org/davic/resources/ResourceStatusEvent")
        .methods(&[m("<init>", FROM_SOURCE, init_source)]),
    ClassDef::class("org/havi/ui/event/HScreenDeviceReleasedEvent", "org/davic/resources/ResourceStatusEvent")
        .methods(&[m("<init>", FROM_SOURCE, init_source)]),
    ClassDef::interface("org/havi/ui/event/HActionListener").implements(&["java/awt/event/ActionListener"]),
    ClassDef::interface("org/havi/ui/event/HFocusListener").implements(&["java/awt/event/FocusListener"]),
    ClassDef::interface("org/havi/ui/event/HKeyListener").implements(&["java/awt/event/KeyListener"]),
    ClassDef::interface("org/havi/ui/event/HAdjustmentListener")
        .implements(LISTENER)
        .methods(&[abst("valueChanged", "(Lorg/havi/ui/event/HAdjustmentEvent;)V")]),
    ClassDef::interface("org/havi/ui/event/HItemListener").implements(LISTENER).methods(&[
        abst("selectionChanged", "(Lorg/havi/ui/event/HItemEvent;)V"),
        abst("currentItemChanged", "(Lorg/havi/ui/event/HItemEvent;)V"),
    ]),
    ClassDef::interface("org/havi/ui/event/HTextListener").implements(LISTENER).methods(&[
        abst("textChanged", "(Lorg/havi/ui/event/HTextEvent;)V"),
        abst("caretMoved", "(Lorg/havi/ui/event/HTextEvent;)V"),
    ]),
    ClassDef::interface("org/havi/ui/event/HBackgroundImageListener").implements(LISTENER).methods(&[
        abst("imageLoaded", "(Lorg/havi/ui/event/HBackgroundImageEvent;)V"),
        abst("imageLoadFailed", "(Lorg/havi/ui/event/HBackgroundImageEvent;)V"),
    ]),
    ClassDef::interface("org/havi/ui/event/HScreenConfigurationListener")
        .implements(LISTENER)
        .methods(&[abst("report", "(Lorg/havi/ui/event/HScreenConfigurationEvent;)V")]),
    ClassDef::interface("org/havi/ui/event/HScreenLocationModifiedListener")
        .implements(LISTENER)
        .methods(&[abst("report", "(Lorg/havi/ui/event/HScreenLocationModifiedEvent;)V")]),
    super::keys::GROUP,
    super::keys::REPRESENTATION,
    ClassDef::class("org/havi/ui/event/HMouseCapabilities", "java/lang/Object").methods(&[
        crate::table::prot("<init>", "()V", crate::table::nop),
        crate::table::stat("getInputDeviceSupported", "()Z", zero),
    ]),
];

fn init_source(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    set_source(c.machine(), recv(a, "<init>")?, ref_arg(a, 1))?;
    Ok(None)
}

fn init_focus(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, transfer: i32) -> Ret {
    let this = recv(a, "HFocusEvent.<init>")?;
    fset(c.machine(), this, "transfer", "I", Value::Int(transfer))?;
    init_basic(a, c, s)
}

/// The interface and method an event id above the AWT range belongs to.
pub fn processor(id: i32) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match id {
        ACTION_PERFORMED => (
            "org/havi/ui/HActionInputPreferred",
            "processHActionEvent",
            "(Lorg/havi/ui/event/HActionEvent;)V",
        ),
        ADJUST..=2005 => (
            "org/havi/ui/HAdjustmentInputPreferred",
            "processHAdjustmentEvent",
            "(Lorg/havi/ui/event/HAdjustmentEvent;)V",
        ),
        ITEM..=2018 => (
            "org/havi/ui/HSelectionInputPreferred",
            "processHItemEvent",
            "(Lorg/havi/ui/event/HItemEvent;)V",
        ),
        TEXT..=2028 => (
            "org/havi/ui/HKeyboardInputPreferred",
            "processHTextEvent",
            "(Lorg/havi/ui/event/HTextEvent;)V",
        ),
        FOCUS_TRANSFER => (
            "org/havi/ui/HNavigationInputPreferred",
            "processHFocusEvent",
            "(Lorg/havi/ui/event/HFocusEvent;)V",
        ),
        _ => return None,
    })
}

pub fn new_event(
    c: &mut NativeCtx<'_>,
    class: &str,
    source: JRef,
    id: i32,
) -> Result<JRef, JavaFault> {
    let e = alloc(c.machine(), class)?;
    event::init(c.machine(), e, source, id)?;
    Ok(e)
}

/// A new `HFocusEvent` that transfers nowhere.
pub fn new_focus_event(c: &mut NativeCtx<'_>, source: JRef, id: i32) -> Result<JRef, JavaFault> {
    let e = new_event(c, FOCUS_EVENT, source, id)?;
    fset(c.machine(), e, "transfer", "I", Value::Int(-1))?;
    Ok(e)
}

pub fn new_action_event(
    c: &mut NativeCtx<'_>,
    source: JRef,
    command: JRef,
) -> Result<JRef, JavaFault> {
    let e = new_event(c, ACTION_EVENT, source, ACTION_PERFORMED)?;
    fset(c.machine(), e, "command", "Ljava/lang/String;", Value::Ref(command))?;
    Ok(e)
}
