//! `HEventMulticaster`: immutable listener chains.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::gui::queue;
use crate::natutil::{alloc, fget_ref, fset, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, prot, prot_field, prot_stat, stat, ClassDef, Mixin, Ret};

use super::fields::is_a;

const MULTICASTER: &str = "org/havi/ui/HEventMulticaster";
const LISTENER: &str = "Ljava/util/EventListener;";
/// Removal recurses on the native stack, so a chain cannot be arbitrarily deep.
const MAX_CHAIN: usize = 1000;

macro_rules! chains {
    ($($listener:literal),+ $(,)?) => {
        Mixin { fields: &[], methods: &[$(
            stat("add", concat!("(L", $listener, ";L", $listener, ";)L", $listener, ";"), join),
            stat("remove", concat!("(L", $listener, ";L", $listener, ";)L", $listener, ";"), cut),
        )+] }
    };
}

macro_rules! forwards {
    ($($event:literal: $($method:literal),+;)+) => {
        Mixin { fields: &[], methods: &[$($(
            m($method, concat!("(L", $event, ";)V"), |a, c, _| {
                forward(a, c, $method, concat!("(L", $event, ";)V"))
            }),
        )+)+] }
    };
}

static CHAINS: Mixin = chains![
    "org/havi/ui/event/HBackgroundImageListener",
    "java/awt/event/WindowListener",
    "org/havi/ui/event/HScreenConfigurationListener",
    "org/havi/ui/event/HScreenLocationModifiedListener",
    "org/havi/ui/event/HTextListener",
    "org/havi/ui/event/HItemListener",
    "org/havi/ui/event/HFocusListener",
    "org/havi/ui/event/HAdjustmentListener",
    "org/havi/ui/event/HActionListener",
    "org/havi/ui/event/HKeyListener",
    "org/davic/resources/ResourceStatusListener",
];

static FORWARDS: Mixin = forwards! {
    "org/havi/ui/event/HBackgroundImageEvent": "imageLoaded", "imageLoadFailed";
    "org/havi/ui/event/HScreenConfigurationEvent": "report";
    "org/havi/ui/event/HScreenLocationModifiedEvent": "report";
    "java/awt/event/WindowEvent": "windowOpened", "windowClosing", "windowClosed", "windowIconified",
        "windowDeiconified", "windowActivated", "windowDeactivated";
    "java/awt/event/ActionEvent": "actionPerformed";
    "java/awt/event/FocusEvent": "focusLost", "focusGained";
    "org/havi/ui/event/HAdjustmentEvent": "valueChanged";
    "org/havi/ui/event/HItemEvent": "selectionChanged", "currentItemChanged";
    "org/havi/ui/event/HTextEvent": "textChanged", "caretMoved";
    "java/awt/event/KeyEvent": "keyTyped", "keyPressed", "keyReleased";
    "org/davic/resources/ResourceStatusEvent": "statusChanged";
};

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(MULTICASTER, "java/lang/Object")
    .implements(&[
        "org/havi/ui/event/HBackgroundImageListener",
        "java/awt/event/WindowListener",
        "org/havi/ui/event/HScreenConfigurationListener",
        "org/havi/ui/event/HScreenLocationModifiedListener",
        "org/havi/ui/event/HTextListener",
        "org/havi/ui/event/HItemListener",
        "org/havi/ui/event/HFocusListener",
        "org/havi/ui/event/HAdjustmentListener",
        "org/havi/ui/event/HActionListener",
        "org/havi/ui/event/HKeyListener",
        "org/davic/resources/ResourceStatusListener",
    ])
    .fields(&[prot_field("a", LISTENER), prot_field("b", LISTENER)])
    .with(&[&CHAINS, &FORWARDS])
    .methods(&[
        stat(
            "add",
            "(Lorg/havi/ui/event/HScreenConfigurationListener;Lorg/havi/ui/event/HScreenConfigurationListener;Lorg/havi/ui/HScreenConfigTemplate;)Lorg/havi/ui/event/HScreenConfigurationListener;",
            join,
        ),
        prot("<init>", "(Ljava/util/EventListener;Ljava/util/EventListener;)V", |a, c, _| {
            link(c, recv(a, "HEventMulticaster.<init>")?, ref_arg(a, 1), ref_arg(a, 2))?;
            Ok(None)
        }),
        prot("remove", "(Ljava/util/EventListener;)Ljava/util/EventListener;", |a, c, _| {
            let rest = without(c, recv(a, "HEventMulticaster.remove")?, ref_arg(a, 1), 0)?;
            Ok(Some(Value::Ref(rest)))
        }),
        prot_stat("addInternal", "(Ljava/util/EventListener;Ljava/util/EventListener;)Ljava/util/EventListener;", join),
        prot_stat("removeInternal", "(Ljava/util/EventListener;Ljava/util/EventListener;)Ljava/util/EventListener;", cut),
    ])];

fn link(c: &mut NativeCtx<'_>, node: JRef, a: JRef, b: JRef) -> Result<(), JavaFault> {
    fset(c.machine(), node, "a", LISTENER, Value::Ref(a))?;
    fset(c.machine(), node, "b", LISTENER, Value::Ref(b))
}

fn pair(c: &mut NativeCtx<'_>, a: JRef, b: JRef) -> Result<JRef, JavaFault> {
    if a.is_null() {
        return Ok(b);
    }
    if b.is_null() {
        return Ok(a);
    }
    let node = alloc(c.machine(), MULTICASTER)?;
    link(c, node, a, b)?;
    Ok(node)
}

fn join(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Ok(Some(Value::Ref(pair(c, ref_arg(a, 0), ref_arg(a, 1))?)))
}

fn cut(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Ok(Some(Value::Ref(removed(c, ref_arg(a, 0), ref_arg(a, 1), 0)?)))
}

fn removed(
    c: &mut NativeCtx<'_>,
    listener: JRef,
    old: JRef,
    depth: usize,
) -> Result<JRef, JavaFault> {
    if depth > MAX_CHAIN {
        return Err(JavaFault::StackOverflowError);
    }
    if listener.is_null() || listener == old {
        return Ok(JRef::NULL);
    }
    if is_a(c, listener, MULTICASTER)? { without(c, listener, old, depth) } else { Ok(listener) }
}

fn without(
    c: &mut NativeCtx<'_>,
    node: JRef,
    old: JRef,
    depth: usize,
) -> Result<JRef, JavaFault> {
    let (a, b) = (fget_ref(c.machine(), node, "a")?, fget_ref(c.machine(), node, "b")?);
    if old == a {
        return Ok(b);
    }
    if old == b {
        return Ok(a);
    }
    let (a2, b2) = (removed(c, a, old, depth + 1)?, removed(c, b, old, depth + 1)?);
    if (a2, b2) == (a, b) { Ok(node) } else { pair(c, a2, b2) }
}

fn forward(a: &[Value], c: &mut NativeCtx<'_>, method: &str, desc: &str) -> Ret {
    let this = recv(a, method)?;
    for side in ["a", "b"] {
        let l = fget_ref(c.machine(), this, side)?;
        if !l.is_null() {
            queue::call_void(c.machine(), l, method, desc, &a[1..])?;
        }
    }
    Ok(None)
}
