//! `java.awt.event`: event classes, listener interfaces and listener dispatch.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::gui::{paint, queue};
use crate::natutil::{self, fget_bool, fget_i32, fget_i64, fget_ref, fset, int_arg, long_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{abst, field, int, long, m, nop, prot_field, ClassDef, Ret};

use super::component::{bool_field, int_field, ref_field, visible_bounds};
use super::keycodes::KEY_FIELDS;
use super::{geom, list, members};

pub const KEY_TYPED: i32 = 400;
pub const KEY_PRESSED: i32 = 401;
pub const KEY_RELEASED: i32 = 402;
pub const FOCUS_GAINED: i32 = 1004;
pub const FOCUS_LOST: i32 = 1005;
pub const COMPONENT_MOVED: i32 = 100;
pub const COMPONENT_RESIZED: i32 = 101;
pub const COMPONENT_SHOWN: i32 = 102;
pub const COMPONENT_HIDDEN: i32 = 103;
pub const ANCESTOR_MOVED: i32 = 1401;
pub const ANCESTOR_RESIZED: i32 = 1402;
pub const SHOWING_CHANGED: i32 = 4;
pub const WINDOW_OPENED: i32 = 200;
pub const ACTION_PERFORMED: i32 = 1001;

pub const MOUSE_CLICKED: i32 = 500;
pub const MOUSE_PRESSED: i32 = 501;
pub const MOUSE_RELEASED: i32 = 502;
pub const MOUSE_MOVED: i32 = 503;
pub const MOUSE_ENTERED: i32 = 504;
pub const MOUSE_EXITED: i32 = 505;
pub const MOUSE_DRAGGED: i32 = 506;
const BUTTON1_MASK: i32 = 16;

const AWT_EVENT: &str = "java/awt/AWTEvent";
const COMPONENT_EVENT: &str = "java/awt/event/ComponentEvent";
const INPUT_EVENT: &str = "java/awt/event/InputEvent";
pub const KEY_EVENT: &str = "java/awt/event/KeyEvent";
const FOCUS_EVENT: &str = "java/awt/event/FocusEvent";
const MOUSE_EVENT: &str = "java/awt/event/MouseEvent";
const LISTENER: &[&str] = &["java/util/EventListener"];

macro_rules! listener {
    ($name:literal, $event:literal, $($method:literal),+) => {
        ClassDef::interface(concat!("java/awt/event/", $name))
            .implements(LISTENER)
            .methods(&[$(abst($method, concat!("(Ljava/awt/event/", $event, ";)V"))),+])
    };
}

pub static CLASSES: [ClassDef; 26] = [
    ClassDef::abstract_class(AWT_EVENT, "java/util/EventObject")
        .fields(&[
            prot_field("id", "I"),
            prot_field("consumed", "Z"),
            int("RESERVED_ID_MAX", 1999),
            long("ACTION_EVENT_MASK", 128),
            long("ADJUSTMENT_EVENT_MASK", 256),
            long("COMPONENT_EVENT_MASK", 1),
            long("CONTAINER_EVENT_MASK", 2),
            long("FOCUS_EVENT_MASK", 4),
            long("HIERARCHY_BOUNDS_EVENT_MASK", 65536),
            long("HIERARCHY_EVENT_MASK", 32768),
            long("INPUT_METHOD_EVENT_MASK", 2048),
            long("INVOCATION_EVENT_MASK", 16384),
            long("ITEM_EVENT_MASK", 512),
            long("KEY_EVENT_MASK", 8),
            long("MOUSE_EVENT_MASK", 16),
            long("MOUSE_MOTION_EVENT_MASK", 32),
            long("MOUSE_WHEEL_EVENT_MASK", 131072),
            long("PAINT_EVENT_MASK", 8192),
            long("TEXT_EVENT_MASK", 1024),
            long("WINDOW_EVENT_MASK", 64),
            long("WINDOW_FOCUS_EVENT_MASK", 524288),
            long("WINDOW_STATE_EVENT_MASK", 262144),
        ])
        .delegates(&[&members::event::AWT_EVENT])
        .methods(&[
            m("<init>", "(Ljava/lang/Object;I)V", |a, c, _| {
                init(c.machine(), recv(a, "AWTEvent.<init>")?, ref_arg(a, 1), int_arg(a, 2))?;
                Ok(None)
            }),
            m("getID", "()I", |a, c, _| int_field(a, c, "id")),
            m("consume", "()V", consume),
            m("isConsumed", "()Z", |a, c, _| bool_field(a, c, "consumed")),
            m("setSource", "(Ljava/lang/Object;)V", |a, c, _| {
                natutil::set_source(c.machine(), recv(a, "AWTEvent.setSource")?, ref_arg(a, 1))?;
                Ok(None)
            }),
        ]),
    ClassDef::class("java/awt/event/ActionEvent", AWT_EVENT)
        .fields(&[
            int("SHIFT_MASK", 1),
            int("CTRL_MASK", 2),
            int("META_MASK", 4),
            int("ALT_MASK", 8),
            int("ACTION_FIRST", ACTION_PERFORMED),
            int("ACTION_LAST", ACTION_PERFORMED),
            int("ACTION_PERFORMED", ACTION_PERFORMED),
            field("command", "Ljava/lang/String;"),
            field("modifiers", "I"),
            field("when", "J"),
        ])
        .delegates(&[&members::event::ACTION])
        .methods(&[
            m("<init>", "(Ljava/lang/Object;ILjava/lang/String;)V", init_action),
            m("<init>", "(Ljava/lang/Object;ILjava/lang/String;I)V", init_action),
            m("<init>", "(Ljava/lang/Object;ILjava/lang/String;JI)V", |a, c, s| {
                let this = recv(a, "ActionEvent.<init>")?;
                fset(c.machine(), this, "when", "J", Value::Long(long_arg(a, 4)))?;
                init_action(&[&a[..4], &a[5..]].concat(), c, s)
            }),
            m("getActionCommand", "()Ljava/lang/String;", |a, c, _| ref_field(a, c, "command")),
            m("getModifiers", "()I", |a, c, _| int_field(a, c, "modifiers")),
        ]),
    ClassDef::class("java/awt/event/ItemEvent", AWT_EVENT)
        .fields(&[
            int("ITEM_FIRST", 701),
            int("ITEM_LAST", 701),
            int("ITEM_STATE_CHANGED", 701),
            int("SELECTED", 1),
            int("DESELECTED", 2),
            field("item", "Ljava/lang/Object;"),
            field("state", "I"),
        ])
        .delegates(&[&members::event::ITEM])
        .methods(&[
            m("<init>", "(Ljava/awt/ItemSelectable;ILjava/lang/Object;I)V", |a, c, s| {
                let this = recv(a, "ItemEvent.<init>")?;
                fset(c.machine(), this, "item", "Ljava/lang/Object;", Value::Ref(ref_arg(a, 3)))?;
                fset(c.machine(), this, "state", "I", Value::Int(int_arg(a, 4)))?;
                init_basic(a, c, s)
            }),
            m("getItemSelectable", "()Ljava/awt/ItemSelectable;", |a, c, _| ref_field(a, c, "source")),
            m("getItem", "()Ljava/lang/Object;", |a, c, _| ref_field(a, c, "item")),
            m("getStateChange", "()I", |a, c, _| int_field(a, c, "state")),
        ]),
    ClassDef::class(COMPONENT_EVENT, AWT_EVENT)
        .fields(&[
            int("COMPONENT_FIRST", COMPONENT_MOVED),
            int("COMPONENT_LAST", COMPONENT_HIDDEN),
            int("COMPONENT_MOVED", COMPONENT_MOVED),
            int("COMPONENT_RESIZED", COMPONENT_RESIZED),
            int("COMPONENT_SHOWN", COMPONENT_SHOWN),
            int("COMPONENT_HIDDEN", COMPONENT_HIDDEN),
        ])
        .delegates(&[&members::event::COMPONENT])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;I)V", init_basic),
            m("getComponent", "()Ljava/awt/Component;", |a, c, _| ref_field(a, c, "source")),
        ]),
    ClassDef::class("java/awt/event/ContainerEvent", COMPONENT_EVENT)
        .fields(&[
            int("CONTAINER_FIRST", 300),
            int("CONTAINER_LAST", 301),
            int("COMPONENT_ADDED", 300),
            int("COMPONENT_REMOVED", 301),
            field("child", "Ljava/awt/Component;"),
        ])
        .delegates(&[&members::event::CONTAINER])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;ILjava/awt/Component;)V", |a, c, s| {
                let this = recv(a, "ContainerEvent.<init>")?;
                fset(c.machine(), this, "child", "Ljava/awt/Component;", Value::Ref(ref_arg(a, 3)))?;
                init_basic(a, c, s)
            }),
            m("getContainer", "()Ljava/awt/Container;", |a, c, _| ref_field(a, c, "source")),
            m("getChild", "()Ljava/awt/Component;", |a, c, _| ref_field(a, c, "child")),
        ]),
    ClassDef::class(FOCUS_EVENT, COMPONENT_EVENT)
        .fields(&[
            int("FOCUS_FIRST", FOCUS_GAINED),
            int("FOCUS_LAST", FOCUS_LOST),
            int("FOCUS_GAINED", FOCUS_GAINED),
            int("FOCUS_LOST", FOCUS_LOST),
            field("temporary", "Z"),
            field("opposite", "Ljava/awt/Component;"),
        ])
        .delegates(&[&members::event::FOCUS_EVENT])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;I)V", init_basic),
            m("<init>", "(Ljava/awt/Component;IZ)V", init_focus),
            m("<init>", "(Ljava/awt/Component;IZLjava/awt/Component;)V", init_focus),
            m("getOppositeComponent", "()Ljava/awt/Component;", |a, c, _| ref_field(a, c, "opposite")),
            m("isTemporary", "()Z", |a, c, _| bool_field(a, c, "temporary")),
        ]),
    ClassDef::abstract_class(INPUT_EVENT, COMPONENT_EVENT)
        .fields(&[
            int("SHIFT_MASK", 1),
            int("CTRL_MASK", 2),
            int("META_MASK", 4),
            int("ALT_MASK", 8),
            int("ALT_GRAPH_MASK", 32),
            int("BUTTON1_MASK", 16),
            int("BUTTON2_MASK", 8),
            int("BUTTON3_MASK", 4),
            int("SHIFT_DOWN_MASK", 64),
            int("CTRL_DOWN_MASK", 128),
            int("META_DOWN_MASK", 256),
            int("ALT_DOWN_MASK", 512),
            int("ALT_GRAPH_DOWN_MASK", 8192),
            int("BUTTON1_DOWN_MASK", 1024),
            int("BUTTON2_DOWN_MASK", 2048),
            int("BUTTON3_DOWN_MASK", 4096),
            field("when", "J"),
            prot_field("modifiers", "I"),
        ])
        .delegates(&[&members::event::INPUT])
        .methods(&[
            m("getWhen", "()J", |a, c, _| {
                Ok(Some(Value::Long(fget_i64(c.machine(), recv(a, "InputEvent.getWhen")?, "when")?)))
            }),
            m("consume", "()V", consume),
            m("isConsumed", "()Z", |a, c, _| bool_field(a, c, "consumed")),
        ]),
    ClassDef::class(KEY_EVENT, INPUT_EVENT)
        .fields(&KEY_FIELDS)
        .delegates(&[&members::event::KEY])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;IJII)V", init_key),
            m("<init>", "(Ljava/awt/Component;IJIIC)V", init_key),
            m("<init>", "(Ljava/awt/Component;IJIICI)V", |a, c, s| {
                let this = recv(a, "KeyEvent.<init>")?;
                fset(c.machine(), this, "location", "I", Value::Int(int_arg(a, 7)))?;
                init_key(a, c, s)
            }),
            m("getKeyLocation", "()I", |a, c, _| int_field(a, c, "location")),
            m("setModifiers", "(I)V", |a, c, _| {
                fset(c.machine(), recv(a, "KeyEvent.setModifiers")?, "modifiers", "I", Value::Int(int_arg(a, 1)))?;
                Ok(None)
            }),
            m("getKeyCode", "()I", |a, c, _| int_field(a, c, "keyCode")),
            m("setKeyCode", "(I)V", |a, c, _| {
                fset(c.machine(), recv(a, "KeyEvent.setKeyCode")?, "keyCode", "I", Value::Int(int_arg(a, 1)))?;
                Ok(None)
            }),
            m("getKeyChar", "()C", |a, c, _| int_field(a, c, "keyChar")),
            m("setKeyChar", "(C)V", |a, c, _| {
                fset(c.machine(), recv(a, "KeyEvent.setKeyChar")?, "keyChar", "I", Value::Int(int_arg(a, 1)))?;
                Ok(None)
            }),
            m("isActionKey", "()Z", |a, c, _| {
                let k = fget_i32(c.machine(), recv(a, "KeyEvent.isActionKey")?, "keyCode")?;
                Ok(Some(Value::Int(matches!(k, 33..=40 | 112..=123 | 224..=227) as i32)))
            }),
        ]),
    ClassDef::class(MOUSE_EVENT, INPUT_EVENT)
        .fields(&[
            int("MOUSE_FIRST", 500),
            int("MOUSE_LAST", 507),
            int("MOUSE_CLICKED", 500),
            int("MOUSE_PRESSED", 501),
            int("MOUSE_RELEASED", 502),
            int("MOUSE_MOVED", 503),
            int("MOUSE_ENTERED", 504),
            int("MOUSE_EXITED", 505),
            int("MOUSE_DRAGGED", 506),
            int("MOUSE_WHEEL", 507),
            int("NOBUTTON", 0),
            int("BUTTON1", 1),
            int("BUTTON2", 2),
            int("BUTTON3", 3),
            field("x", "I"),
            field("y", "I"),
            field("clickCount", "I"),
            field("popupTrigger", "Z"),
            field("button", "I"),
            field("screenX", "I"),
            field("screenY", "I"),
        ])
        .delegates(&[&members::event::MOUSE_EVENT])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;IJIIIIZ)V", init_mouse),
            m("<init>", "(Ljava/awt/Component;IJIIIIZI)V", init_mouse),
            m("<init>", "(Ljava/awt/Component;IJIIIIIIZI)V", |a, c, s| {
                init_mouse(&[&a[..7], &a[9..]].concat(), c, s)?;
                let this = recv(a, "MouseEvent.<init>")?;
                for (i, f) in ["screenX", "screenY"].into_iter().enumerate() {
                    fset(c.machine(), this, f, "I", Value::Int(int_arg(a, i + 7)))?;
                }
                Ok(None)
            }),
            m("getXOnScreen", "()I", |a, c, _| int_field(a, c, "screenX")),
            m("getYOnScreen", "()I", |a, c, _| int_field(a, c, "screenY")),
            m("getX", "()I", |a, c, _| int_field(a, c, "x")),
            m("getY", "()I", |a, c, _| int_field(a, c, "y")),
            m("getPoint", "()Ljava/awt/Point;", |a, c, _| {
                let this = recv(a, "MouseEvent.getPoint")?;
                let (x, y) = (fget_i32(c.machine(), this, "x")?, fget_i32(c.machine(), this, "y")?);
                Ok(Some(Value::Ref(geom::new_point(c.machine(), x, y)?)))
            }),
            m("getClickCount", "()I", |a, c, _| int_field(a, c, "clickCount")),
            m("getButton", "()I", |a, c, _| int_field(a, c, "button")),
            m("isPopupTrigger", "()Z", |a, c, _| bool_field(a, c, "popupTrigger")),
            m("translatePoint", "(II)V", |a, c, _| {
                let this = recv(a, "MouseEvent.translatePoint")?;
                for (i, f) in ["x", "y"].into_iter().enumerate() {
                    let v = fget_i32(c.machine(), this, f)?.wrapping_add(int_arg(a, i + 1));
                    fset(c.machine(), this, f, "I", Value::Int(v))?;
                }
                Ok(None)
            }),
        ]),
    ClassDef::class("java/awt/event/PaintEvent", COMPONENT_EVENT)
        .fields(&[
            int("PAINT_FIRST", 800),
            int("PAINT_LAST", 801),
            int("PAINT", 800),
            int("UPDATE", 801),
            field("rect", "Ljava/awt/Rectangle;"),
        ])
        .delegates(&[&members::event::PAINT])
        .methods(&[
            m("<init>", "(Ljava/awt/Component;ILjava/awt/Rectangle;)V", |a, c, s| {
                let this = recv(a, "PaintEvent.<init>")?;
                fset(c.machine(), this, "rect", "Ljava/awt/Rectangle;", Value::Ref(ref_arg(a, 3)))?;
                init_basic(a, c, s)
            }),
            m("getUpdateRect", "()Ljava/awt/Rectangle;", |a, c, _| ref_field(a, c, "rect")),
            m("setUpdateRect", "(Ljava/awt/Rectangle;)V", |a, c, _| {
                let this = recv(a, "PaintEvent.setUpdateRect")?;
                fset(c.machine(), this, "rect", "Ljava/awt/Rectangle;", Value::Ref(ref_arg(a, 1)))?;
                Ok(None)
            }),
        ]),
    ClassDef::class("java/awt/event/WindowEvent", COMPONENT_EVENT)
        .fields(&[
            int("WINDOW_FIRST", WINDOW_OPENED),
            int("WINDOW_LAST", 209),
            int("WINDOW_OPENED", WINDOW_OPENED),
            int("WINDOW_CLOSING", 201),
            int("WINDOW_CLOSED", 202),
            int("WINDOW_ICONIFIED", 203),
            int("WINDOW_DEICONIFIED", 204),
            int("WINDOW_ACTIVATED", 205),
            int("WINDOW_DEACTIVATED", 206),
            int("WINDOW_GAINED_FOCUS", 207),
            int("WINDOW_LOST_FOCUS", 208),
            field("opposite", "Ljava/awt/Window;"),
            field("oldState", "I"),
            field("newState", "I"),
            int("WINDOW_STATE_CHANGED", 209),
        ])
        .delegates(&[&members::event::WINDOW_EVENT])
        .methods(&[
            m("<init>", "(Ljava/awt/Window;I)V", init_basic),
            m("<init>", "(Ljava/awt/Window;III)V", |a, c, s| init_window(a, c, s, JRef::NULL, 3)),
            m("<init>", "(Ljava/awt/Window;ILjava/awt/Window;)V", |a, c, s| init_window(a, c, s, ref_arg(a, 3), 4)),
            m("<init>", "(Ljava/awt/Window;ILjava/awt/Window;II)V", |a, c, s| {
                init_window(a, c, s, ref_arg(a, 3), 4)
            }),
            m("getOppositeWindow", "()Ljava/awt/Window;", |a, c, _| ref_field(a, c, "opposite")),
            m("getOldState", "()I", |a, c, _| int_field(a, c, "oldState")),
            m("getNewState", "()I", |a, c, _| int_field(a, c, "newState")),
            m("getWindow", "()Ljava/awt/Window;", |a, c, _| ref_field(a, c, "source")),
        ]),
    listener!("ActionListener", "ActionEvent", "actionPerformed"),
    listener!("ItemListener", "ItemEvent", "itemStateChanged"),
    listener!("KeyListener", "KeyEvent", "keyTyped", "keyPressed", "keyReleased"),
    listener!("FocusListener", "FocusEvent", "focusGained", "focusLost"),
    listener!(
        "MouseListener", "MouseEvent",
        "mouseClicked", "mousePressed", "mouseReleased", "mouseEntered", "mouseExited"
    ),
    listener!("MouseMotionListener", "MouseEvent", "mouseDragged", "mouseMoved"),
    listener!(
        "ComponentListener", "ComponentEvent",
        "componentResized", "componentMoved", "componentShown", "componentHidden"
    ),
    listener!("ContainerListener", "ContainerEvent", "componentAdded", "componentRemoved"),
    listener!(
        "WindowListener", "WindowEvent",
        "windowOpened", "windowClosing", "windowClosed", "windowIconified",
        "windowDeiconified", "windowActivated", "windowDeactivated"
    ),
    adapter("java/awt/event/KeyAdapter", &["java/awt/event/KeyListener"], &[
        m("<init>", "()V", nop),
        m("keyTyped", "(Ljava/awt/event/KeyEvent;)V", nop),
        m("keyPressed", "(Ljava/awt/event/KeyEvent;)V", nop),
        m("keyReleased", "(Ljava/awt/event/KeyEvent;)V", nop),
    ]),
    adapter("java/awt/event/FocusAdapter", &["java/awt/event/FocusListener"], &[
        m("<init>", "()V", nop),
        m("focusGained", "(Ljava/awt/event/FocusEvent;)V", nop),
        m("focusLost", "(Ljava/awt/event/FocusEvent;)V", nop),
    ]),
    adapter("java/awt/event/ComponentAdapter", &["java/awt/event/ComponentListener"], &[
        m("<init>", "()V", nop),
        m("componentResized", "(Ljava/awt/event/ComponentEvent;)V", nop),
        m("componentMoved", "(Ljava/awt/event/ComponentEvent;)V", nop),
        m("componentShown", "(Ljava/awt/event/ComponentEvent;)V", nop),
        m("componentHidden", "(Ljava/awt/event/ComponentEvent;)V", nop),
    ]),
    adapter("java/awt/event/MouseAdapter", &[
        "java/awt/event/MouseListener",
        "java/awt/event/MouseMotionListener",
        "java/awt/event/MouseWheelListener",
    ], &[
        m("<init>", "()V", nop),
        m("mouseClicked", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mousePressed", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mouseReleased", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mouseEntered", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mouseExited", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mouseDragged", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mouseMoved", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mouseWheelMoved", "(Ljava/awt/event/MouseWheelEvent;)V", nop),
    ]),
    adapter("java/awt/event/MouseMotionAdapter", &["java/awt/event/MouseMotionListener"], &[
        m("<init>", "()V", nop),
        m("mouseDragged", "(Ljava/awt/event/MouseEvent;)V", nop),
        m("mouseMoved", "(Ljava/awt/event/MouseEvent;)V", nop),
    ]),
    adapter("java/awt/event/WindowAdapter", &[
        "java/awt/event/WindowListener",
        "java/awt/event/WindowFocusListener",
        "java/awt/event/WindowStateListener",
    ], &[
        m("<init>", "()V", nop),
        m("windowOpened", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowClosing", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowClosed", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowIconified", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowDeiconified", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowActivated", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowDeactivated", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowGainedFocus", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowLostFocus", "(Ljava/awt/event/WindowEvent;)V", nop),
        m("windowStateChanged", "(Ljava/awt/event/WindowEvent;)V", nop),
    ]),
];

const fn adapter(
    name: &'static str,
    interfaces: &'static [&'static str],
    methods: &'static [crate::table::Method],
) -> ClassDef {
    ClassDef::abstract_class(name, "java/lang/Object").implements(interfaces).methods(methods)
}

pub(crate) fn init(machine: &mut Machine, this: JRef, source: JRef, id: i32) -> Result<(), JavaFault> {
    natutil::set_source(machine, this, source)?;
    fset(machine, this, "id", "I", Value::Int(id))
}

pub(crate) fn init_basic(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    init(c.machine(), recv(a, "<init>")?, ref_arg(a, 1), int_arg(a, 2))?;
    Ok(None)
}

pub(crate) fn init_action(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "ActionEvent.<init>")?;
    fset(c.machine(), this, "command", "Ljava/lang/String;", Value::Ref(ref_arg(a, 3)))?;
    fset(c.machine(), this, "modifiers", "I", Value::Int(int_arg(a, 4)))?;
    init_basic(a, c, s)
}

pub(crate) fn init_key(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let ch = if a.len() > 6 { int_arg(a, 6) } else { int_arg(a, 5) };
    fill_key(
        c.machine(),
        recv(a, "KeyEvent.<init>")?,
        (ref_arg(a, 1), int_arg(a, 2)),
        long_arg(a, 3),
        [int_arg(a, 4), int_arg(a, 5), ch],
    )?;
    Ok(None)
}

fn fill_key(
    machine: &mut Machine,
    this: JRef,
    (source, id): (JRef, i32),
    when: i64,
    [modifiers, code, ch]: [i32; 3],
) -> Result<(), JavaFault> {
    init(machine, this, source, id)?;
    fset(machine, this, "when", "J", Value::Long(when))?;
    fset(machine, this, "modifiers", "I", Value::Int(modifiers))?;
    fset(machine, this, "keyCode", "I", Value::Int(code))?;
    fset(machine, this, "keyChar", "I", Value::Int(ch))
}

fn init_mouse(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "MouseEvent.<init>")?;
    fset(c.machine(), this, "when", "J", Value::Long(long_arg(a, 3)))?;
    for (i, f) in ["modifiers", "x", "y", "clickCount"].into_iter().enumerate() {
        fset(c.machine(), this, f, "I", Value::Int(int_arg(a, i + 4)))?;
    }
    fset(c.machine(), this, "popupTrigger", "Z", Value::Int(int_arg(a, 8)))?;
    fset(c.machine(), this, "button", "I", Value::Int(int_arg(a, 9)))?;
    init_basic(a, c, s)?;
    let origin = visible_bounds(c.machine(), ref_arg(a, 1)).0;
    fset(c.machine(), this, "screenX", "I", Value::Int(origin.0.saturating_add(int_arg(a, 5))))?;
    fset(c.machine(), this, "screenY", "I", Value::Int(origin.1.saturating_add(int_arg(a, 6))))?;
    Ok(None)
}

/// `states` is the index of the old and new state arguments, which may be missing.
fn init_window(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, opposite: JRef, states: usize) -> Ret {
    let this = recv(a, "WindowEvent.<init>")?;
    fset(c.machine(), this, "opposite", "Ljava/awt/Window;", Value::Ref(opposite))?;
    fset(c.machine(), this, "oldState", "I", Value::Int(int_arg(a, states)))?;
    fset(c.machine(), this, "newState", "I", Value::Int(int_arg(a, states + 1)))?;
    init_basic(a, c, s)
}

fn init_focus(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "FocusEvent.<init>")?;
    fset(c.machine(), this, "temporary", "Z", Value::Int(int_arg(a, 3)))?;
    fset(c.machine(), this, "opposite", "Ljava/awt/Component;", Value::Ref(ref_arg(a, 4)))?;
    init_basic(a, c, s)
}

fn consume(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    fset(c.machine(), recv(a, "consume")?, "consumed", "Z", Value::Int(1))?;
    Ok(None)
}

pub fn new_key_event(
    machine: &mut Machine,
    source: JRef,
    id: i32,
    when: i64,
    modifiers: i32,
    code: i32,
    ch: i32,
) -> Result<JRef, JavaFault> {
    let e = natutil::alloc(machine, KEY_EVENT)?;
    fill_key(machine, e, (source, id), when, [modifiers, code, ch])?;
    Ok(e)
}

/// Of the first button; moving and hovering have no button.
pub fn new_mouse_event(
    machine: &mut Machine,
    source: JRef,
    id: i32,
    when: i64,
    held: bool,
    (x, y): (i32, i32),
    screen: (i32, i32),
) -> Result<JRef, JavaFault> {
    let e = natutil::alloc(machine, MOUSE_EVENT)?;
    let by_button = matches!(id, MOUSE_CLICKED | MOUSE_PRESSED | MOUSE_RELEASED);
    fset(machine, e, "when", "J", Value::Long(when))?;
    for (name, value) in [
        ("modifiers", if held { BUTTON1_MASK } else { 0 }),
        ("x", x),
        ("y", y),
        ("screenX", screen.0),
        ("screenY", screen.1),
        ("clickCount", i32::from(id == MOUSE_CLICKED)),
        ("button", i32::from(by_button)),
    ] {
        fset(machine, e, name, "I", Value::Int(value))?;
    }
    init(machine, e, source, id)?;
    Ok(e)
}

pub fn new_focus_event(
    machine: &mut Machine,
    source: JRef,
    id: i32,
    opposite: Option<JRef>,
) -> Result<JRef, JavaFault> {
    let e = natutil::alloc(machine, FOCUS_EVENT)?;
    init(machine, e, source, id)?;
    let opposite = Value::Ref(opposite.unwrap_or(JRef::NULL));
    fset(machine, e, "opposite", "Ljava/awt/Component;", opposite)?;
    Ok(e)
}

/// Queue a `ComponentEvent` if anything listens for it.
pub fn post_component_event(
    machine: &mut Machine,
    s: &Session,
    c: JRef,
    id: i32,
) -> Result<(), JavaFault> {
    if list::items(machine, c, "componentListeners").is_empty() {
        return Ok(());
    }
    let e = natutil::alloc(machine, COMPONENT_EVENT)?;
    init(machine, e, c, id)?;
    let context = paint::scene_of(machine, s, c).and_then(|s| s.context);
    queue::post_event(machine, s, context, e).map(|_| ())
}

/// Listener methods by event id, and their descriptor.
pub struct Listeners {
    desc: &'static str,
    methods: &'static [(i32, &'static str)],
}

pub const KEYS: &Listeners = &Listeners {
    desc: "(Ljava/awt/event/KeyEvent;)V",
    methods: &[(KEY_TYPED, "keyTyped"), (KEY_PRESSED, "keyPressed"), (KEY_RELEASED, "keyReleased")],
};
pub const FOCUS: &Listeners = &Listeners {
    desc: "(Ljava/awt/event/FocusEvent;)V",
    methods: &[(FOCUS_GAINED, "focusGained"), (FOCUS_LOST, "focusLost")],
};
pub const WINDOW: &Listeners = &Listeners {
    desc: "(Ljava/awt/event/WindowEvent;)V",
    methods: &[
        (WINDOW_OPENED, "windowOpened"),
        (201, "windowClosing"),
        (202, "windowClosed"),
        (203, "windowIconified"),
        (204, "windowDeiconified"),
        (205, "windowActivated"),
        (206, "windowDeactivated"),
    ],
};

/// Call the listeners in a component's list field for an event.
pub fn fire(a: &[Value], c: &mut NativeCtx<'_>, field: &str, kind: &Listeners) -> Ret {
    let this = recv(a, field)?;
    let e = ref_arg(a, 1);
    let id = fget_i32(c.machine(), e, "id")?;
    let Some((_, method)) = kind.methods.iter().find(|(i, _)| *i == id) else { return Ok(None) };
    for l in list::items(c.machine(), this, field) {
        queue::call_void(c.machine(), l, method, kind.desc, &[Value::Ref(e)])?;
    }
    Ok(None)
}

pub fn is_consumed(machine: &mut Machine, e: JRef) -> bool {
    fget_bool(machine, e, "consumed").unwrap_or(0) != 0
}

pub fn source(machine: &mut Machine, e: JRef) -> Result<JRef, JavaFault> {
    fget_ref(machine, e, "source")
}
