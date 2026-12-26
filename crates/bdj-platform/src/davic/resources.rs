//! `org.davic.resources`: who holds a scarce resource and how it is asked to give it up.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ACCESS_ABSTRACT, ACCESS_INTERFACE, ACCESS_NATIVE, ACCESS_PUBLIC,
};
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use crate::davic::{
    PKG, RESOURCE_CLIENT, RESOURCE_PROXY, RESOURCE_STATUS_EVENT, RESOURCE_STATUS_LISTENER,
    RESOURCE_SERVER,
};
use crate::natutil;
use crate::session::Session;

const OBJECT: &str = "java/lang/Object";
const EVENT_LISTENER: &str = "java/util/EventListener";
const EVENT_OBJECT: &str = "java/util/EventObject";

pub fn resource_client_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, desc) in [
        (
            "requestRelease",
            "(Lorg/davic/resources/ResourceProxy;Ljava/lang/Object;)Z",
        ),
        ("release", "(Lorg/davic/resources/ResourceProxy;)V"),
        ("notifyRelease", "(Lorg/davic/resources/ResourceProxy;)V"),
    ] {
        b.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, name, desc);
    }
    b.build(RESOURCE_CLIENT, Some(OBJECT), ACCESS_PUBLIC | ACCESS_INTERFACE)
}

pub fn resource_proxy_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "getClient",
        "()Lorg/davic/resources/ResourceClient;",
    );
    b.build(RESOURCE_PROXY, Some(OBJECT), ACCESS_PUBLIC | ACCESS_INTERFACE)
}

pub fn resource_server_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for name in [
        "addResourceStatusEventListener",
        "removeResourceStatusEventListener",
    ] {
        b.method(
            ACCESS_PUBLIC | ACCESS_ABSTRACT,
            name,
            "(Lorg/davic/resources/ResourceStatusListener;)V",
        );
    }
    b.build(RESOURCE_SERVER, Some(OBJECT), ACCESS_PUBLIC | ACCESS_INTERFACE)
}

pub fn resource_status_listener_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "statusChanged",
        "(Lorg/davic/resources/ResourceStatusEvent;)V",
    );
    b.build_with_interfaces(
        RESOURCE_STATUS_LISTENER,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[EVENT_LISTENER],
    )
}

pub fn resource_status_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Ljava/lang/Object;)V");
    b.build(RESOURCE_STATUS_EVENT, Some(EVENT_OBJECT), ACCESS_PUBLIC)
}

/// The native constructor. It stores the source itself because a native cannot call `super`.
pub fn status_event_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "ResourceStatusEvent.<init>")?;
    let source = natutil::ref_arg(args, 1);
    natutil::set_source(ctx.machine(), this, source)?;
    Ok(None)
}

/// Call `statusChanged` on every listener. One that throws is logged and does not stop the others.
pub fn send_status_event(
    ctx: &mut NativeCtx<'_>,
    s: &Session,
    event: JRef,
) {
    for listener in s.status_listeners(ctx.machine()) {
        if let Err(e) = crate::natutil::call_void(
            ctx,
            listener,
            "statusChanged",
            "(Lorg/davic/resources/ResourceStatusEvent;)V",
            &[Value::Ref(event)],
        ) {
            s.log("error", PKG, &format!("statusChanged listener failed: {e}"));
        }
    }
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        let s = Arc::clone(&s);
        reg.register(
            RESOURCE_STATUS_EVENT,
            "<init>",
            "(Ljava/lang/Object;)V",
            move |args, ctx| status_event_init(args, ctx, &s),
        );
    });
}