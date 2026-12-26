//! AWT event delivery on the owning application's event thread.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value, VmError};

use crate::natutil::{self, fget_i32, fget_ref, fset};
use crate::session::Session;
use crate::table::{field, m, ClassDef, Ret};

/// `org/bodyjar/gui/AwtCallback`, one queued AWT event.
pub const AWT_CALLBACK: &str = "org/bodyjar/gui/AwtCallback";

/// Names the per-application AWT event thread.
pub const THREAD_NAME: &str = "AWTEvent";

const DISPATCH: i32 = 0;
pub const PAINT: i32 = 1;
const OBSERVE: i32 = 2;

pub fn on_event_thread(machine: &Machine) -> bool {
    machine.current_thread_name().contains(THREAD_NAME)
}

/// The delivery callback.
pub static CLASSES: [ClassDef; 1] = [ClassDef::class(AWT_CALLBACK, crate::app::CALLBACK)
    .fields(&[
        field("kind", "I"),
        field("target", "Ljava/lang/Object;"),
        field("event", "Ljava/lang/Object;"),
    ])
    .methods(&[m("call", "()V", call)])];

pub fn call_void(
    machine: &mut Machine,
    target: JRef,
    name: &str,
    desc: &str,
    args: &[Value],
) -> Result<(), JavaFault> {
    match machine.call_method(target, name, desc, args) {
        Ok(_) => Ok(()),
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what }))
            if what.ends_with("returned void") =>
        {
            Ok(())
        }
        Err(e) => Err(natutil::jf(e)),
    }
}

/// Queue an event for its source; the callback that carries it, unless it was handled at once.
pub fn post_event(
    machine: &mut Machine,
    session: &Session,
    context: Option<JRef>,
    event: JRef,
) -> Result<Option<JRef>, JavaFault> {
    post(machine, session, context, DISPATCH, JRef::NULL, event)
}

pub fn event_of(machine: &mut Machine, action: JRef) -> Result<JRef, JavaFault> {
    if fget_i32(machine, action, "kind")? == DISPATCH {
        fget_ref(machine, action, "event")
    } else {
        Ok(JRef::NULL)
    }
}

pub fn post_paint(
    machine: &mut Machine,
    session: &Session,
    context: Option<JRef>,
) -> Result<(), JavaFault> {
    post(machine, session, context, PAINT, JRef::NULL, JRef::NULL).map(|_| ())
}

/// Queue the completion callback of an image for its observer.
pub fn post_observe(
    machine: &mut Machine,
    session: &Session,
    context: Option<JRef>,
    image: JRef,
    observer: JRef,
) -> Result<(), JavaFault> {
    post(machine, session, context, OBSERVE, image, observer).map(|_| ())
}

fn post(
    machine: &mut Machine,
    session: &Session,
    context: Option<JRef>,
    kind: i32,
    target: JRef,
    event: JRef,
) -> Result<Option<JRef>, JavaFault> {
    let queue = context
        .and_then(|c| session.context(c))
        .filter(|r| !r.released && !r.awt_q.is_null())
        .map(|r| r.awt_q);
    let Some(queue) = queue else {
        // No application event thread: a host-driven world dispatches inline.
        return perform(machine, session, kind, target, event).map(|()| None);
    };
    let action = natutil::alloc(machine, AWT_CALLBACK)?;
    fset(machine, action, "kind", "I", Value::Int(kind))?;
    fset(machine, action, "target", "Ljava/lang/Object;", Value::Ref(target))?;
    fset(machine, action, "event", "Ljava/lang/Object;", Value::Ref(event))?;
    call_void(machine, queue, "put", "(Lorg/bodyjar/Callback;)V", &[Value::Ref(action)])?;
    Ok(Some(action))
}

fn call(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = natutil::recv(args, AWT_CALLBACK)?;
    let machine = ctx.machine();
    let kind = fget_i32(machine, this, "kind")?;
    let target = fget_ref(machine, this, "target")?;
    let event = fget_ref(machine, this, "event")?;
    perform(machine, s, kind, target, event)?;
    Ok(None)
}

fn perform(
    machine: &mut Machine,
    session: &Session,
    kind: i32,
    target: JRef,
    event: JRef,
) -> Result<(), JavaFault> {
    match kind {
        PAINT => super::paint::paint_damage(machine, session),
        OBSERVE => crate::awt::image::notify_observer(machine, session, target, event),
        _ => machine
            .invoke_static("java/awt/EventQueue", "deliver", "(Ljava/awt/AWTEvent;)V", &[Value::Ref(event)])
            .map(|_| ())
            .map_err(natutil::jf),
    }
}
