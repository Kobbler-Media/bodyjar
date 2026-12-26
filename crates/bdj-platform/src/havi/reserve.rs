//! Reserving screen devices for one application at a time.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::list;
use crate::gui::{self, queue};
use crate::natutil::{alloc, fget_ref, fset, recv, ref_arg, set_source};
use crate::session::Session;
use crate::table::Ret;
use crate::app::context;

use super::backdrop;

/// Thrown at applications that change a device they did not reserve.
pub const DENIED: &str = "org/havi/ui/HPermissionDeniedException";
const STATUS_CHANGED: &str = "(Lorg/davic/resources/ResourceStatusEvent;)V";
const DEVICES: [&str; 3] =
    ["org/havi/ui/HGraphicsDevice", "org/havi/ui/HVideoDevice", "org/havi/ui/HBackgroundDevice"];

fn caller(c: &mut NativeCtx<'_>, s: &Session) -> JRef {
    context::current(c.machine(), s).unwrap_or(JRef::NULL)
}

pub fn is_held(c: &mut NativeCtx<'_>, s: &Session, device: JRef) -> Result<bool, JavaFault> {
    let owner = caller(c, s);
    let machine = c.machine();
    Ok(!fget_ref(machine, device, "client")?.is_null() && fget_ref(machine, device, "owner")? == owner)
}

pub fn reserve(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, client) = (recv(a, "reserveDevice")?, ref_arg(a, 1));
    if client.is_null() {
        return Err(JavaFault::IllegalArgumentException { what: "null resource client".into() });
    }
    let holder = fget_ref(c.machine(), this, "client")?;
    if holder == client {
        return Ok(Some(Value::Int(1)));
    }
    if !holder.is_null() {
        let args = [Value::Ref(this), Value::Ref(JRef::NULL)];
        let desc = "(Lorg/davic/resources/ResourceProxy;Ljava/lang/Object;)Z";
        if !matches!(c.call_method(holder, "requestRelease", desc, &args)?, Value::Int(1)) {
            return Ok(Some(Value::Int(0)));
        }
    }
    let owner = caller(c, s);
    assign(c.machine(), this, client, owner)?;
    Ok(Some(Value::Int(1)))
}

pub fn release(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "releaseDevice")?;
    if is_held(c, s, this)? {
        assign(c.machine(), this, JRef::NULL, JRef::NULL)?;
    }
    Ok(None)
}

fn assign(machine: &mut Machine, device: JRef, client: JRef, owner: JRef) -> Result<(), JavaFault> {
    fset(machine, device, "client", "Lorg/davic/resources/ResourceClient;", Value::Ref(client))?;
    fset(machine, device, "owner", "Ljava/lang/Object;", Value::Ref(owner))?;
    let listeners = list::items(machine, device, "statusListeners");
    if listeners.is_empty() {
        return Ok(());
    }
    let e = alloc(
        machine,
        if client.is_null() {
            "org/havi/ui/event/HScreenDeviceReleasedEvent"
        } else {
            "org/havi/ui/event/HScreenDeviceReservedEvent"
        },
    )?;
    set_source(machine, e, device)?;
    for l in listeners {
        queue::call_void(machine, l, "statusChanged", STATUS_CHANGED, &[Value::Ref(e)])?;
    }
    Ok(())
}

/// Release what an application that ended still holds, and the background it showed.
pub fn forget_context(machine: &mut Machine, s: &Session, app: JRef) -> Result<(), JavaFault> {
    for device in DEVICES {
        let Some(device) = gui::existing_singleton(s, device) else { continue };
        if fget_ref(machine, device, "owner")? == app {
            assign(machine, device, JRef::NULL, JRef::NULL)?;
            backdrop::reset(machine, s, device)?;
        }
    }
    Ok(())
}
