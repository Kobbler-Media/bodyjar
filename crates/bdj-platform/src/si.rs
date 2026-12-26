//! The `javax.tv.service.selection` contexts: every application shares the one that
//! plays the disc's titles.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ACCESS_ABSTRACT, ACCESS_INTERFACE, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use crate::natutil;
use crate::session::Session;

const OBJECT: &str = "java/lang/Object";
const EXCEPTION: &str = "java/lang/Exception";
const EVENT_OBJECT: &str = "java/util/EventObject";
const EVENT_LISTENER: &str = "java/util/EventListener";

pub const INVALID_LOCATOR_EXCEPTION: &str = "javax/tv/locator/InvalidLocatorException";
pub const SERVICE_CONTEXT: &str = "javax/tv/service/selection/ServiceContext";
pub const SERVICE_CONTEXT_FACTORY: &str = "javax/tv/service/selection/ServiceContextFactory";
/// `javax/tv/service/selection/SharedContextFactory`.
pub const SHARED_CONTEXT_FACTORY: &str =
    "javax/tv/service/selection/SharedContextFactory";
pub const SERVICE_CONTEXT_EVENT: &str = "javax/tv/service/selection/ServiceContextEvent";
pub const SERVICE_CONTEXT_LISTENER: &str = "javax/tv/service/selection/ServiceContextListener";
pub const SERVICE_CONTEXT_EXCEPTION: &str = "javax/tv/service/selection/ServiceContextException";
pub const INVALID_SERVICE_COMPONENT_EXCEPTION: &str =
    "javax/tv/service/selection/InvalidServiceComponentException";
pub const INSUFFICIENT_RESOURCES_EXCEPTION: &str =
    "javax/tv/service/selection/InsufficientResourcesException";

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (SERVICE_CONTEXT, service_context_bytes()),
        (
            SERVICE_CONTEXT_FACTORY,
            service_context_factory_bytes(),
        ),
        (
            SHARED_CONTEXT_FACTORY,
            service_context_factory_impl_bytes(),
        ),
        (
            SERVICE_CONTEXT_EVENT,
            service_context_event_bytes(),
        ),
        (
            SERVICE_CONTEXT_LISTENER,
            service_context_listener_bytes(),
        ),
        (
            SERVICE_CONTEXT_EXCEPTION,
            service_context_exception_bytes(),
        ),
        (
            INVALID_SERVICE_COMPONENT_EXCEPTION,
            invalid_service_component_exception_bytes(),
        ),
        (
            INSUFFICIENT_RESOURCES_EXCEPTION,
            insufficient_resources_exception_bytes(),
        ),
    ]
}

pub fn service_context_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, desc) in [
        ("stop", "()V"),
        ("destroy", "()V"),
        ("select", "(Ljavax/tv/service/Service;)V"),
        ("select", "([Ljavax/tv/locator/Locator;)V"),
        (
            "getServiceContentHandlers",
            "()[Ljavax/tv/service/selection/ServiceContentHandler;",
        ),
        ("getService", "()Ljavax/tv/service/Service;"),
        (
            "addListener",
            "(Ljavax/tv/service/selection/ServiceContextListener;)V",
        ),
        (
            "removeListener",
            "(Ljavax/tv/service/selection/ServiceContextListener;)V",
        ),
    ] {
        b.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, name, desc);
    }
    b.build_with_interfaces(
        SERVICE_CONTEXT,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[],
    )
}

pub fn service_context_factory_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE;
    b.method(
        nat_static,
        "getInstance",
        "()Ljavax/tv/service/selection/ServiceContextFactory;",
    );
    for (name, desc) in [
        ("createServiceContext", "()Ljavax/tv/service/selection/ServiceContext;"),
        (
            "getServiceContexts",
            "()[Ljavax/tv/service/selection/ServiceContext;",
        ),
        (
            "getServiceContext",
            "(Ljavax/tv/xlet/XletContext;)Ljavax/tv/service/selection/ServiceContext;",
        ),
    ] {
        b.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, name, desc);
    }
    b.build(
        SERVICE_CONTEXT_FACTORY,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
    )
}

/// The factory's implementation. Every context it returns is the shared `DiscTitleContext`.
pub fn service_context_factory_impl_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "()V");
    b.method(nat_static, "getInstance", "()Ljavax/tv/service/selection/SharedContextFactory;");
    b.method(nat_static, "shutdown", "()V");
    for (name, desc) in [
        ("createServiceContext", "()Ljavax/tv/service/selection/ServiceContext;"),
        (
            "getServiceContexts",
            "()[Ljavax/tv/service/selection/ServiceContext;",
        ),
        (
            "getServiceContext",
            "(Ljavax/tv/xlet/XletContext;)Ljavax/tv/service/selection/ServiceContext;",
        ),
    ] {
        b.method(nat, name, desc);
    }
    b.build(SHARED_CONTEXT_FACTORY, Some(SERVICE_CONTEXT_FACTORY), ACCESS_PUBLIC)
}

pub fn service_context_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Ljavax/tv/service/selection/ServiceContext;)V");
    b.method(
        nat,
        "getServiceContext",
        "()Ljavax/tv/service/selection/ServiceContext;",
    );
    b.build(SERVICE_CONTEXT_EVENT, Some(EVENT_OBJECT), ACCESS_PUBLIC)
}

pub fn service_context_listener_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "receiveServiceContextEvent",
        "(Ljavax/tv/service/selection/ServiceContextEvent;)V",
    );
    b.build_with_interfaces(
        SERVICE_CONTEXT_LISTENER,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[EVENT_LISTENER],
    )
}

pub fn service_context_exception_bytes() -> Vec<u8> {
    exception_class_bytes(SERVICE_CONTEXT_EXCEPTION, EXCEPTION)
}

pub fn invalid_service_component_exception_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(
        bdj_corelib::emitter::ACCESS_PRIVATE,
        "component",
        "Ljavax/tv/locator/Locator;",
    );
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Ljavax/tv/locator/Locator;)V");
    b.method(
        nat,
        "<init>",
        "(Ljavax/tv/locator/Locator;Ljava/lang/String;)V",
    );
    b.method(
        nat,
        "getInvalidServiceComponent",
        "()Ljavax/tv/locator/Locator;",
    );
    b.build(
        INVALID_SERVICE_COMPONENT_EXCEPTION,
        Some(SERVICE_CONTEXT_EXCEPTION),
        ACCESS_PUBLIC,
    )
}

pub fn insufficient_resources_exception_bytes() -> Vec<u8> {
    exception_class_bytes(INSUFFICIENT_RESOURCES_EXCEPTION, SERVICE_CONTEXT_EXCEPTION)
}

fn exception_class_bytes(name: &str, super_name: &str) -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "()V");
    b.method(nat, "<init>", "(Ljava/lang/String;)V");
    b.build(name, Some(super_name), ACCESS_PUBLIC)
}

fn sc_factory_get_instance(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let f = natutil::alloc(ctx.machine(), SHARED_CONTEXT_FACTORY)?;
    natutil::call_void(ctx, f, "<init>", "()V", &[])?;
    Ok(Some(Value::Ref(f)))
}

fn sc_factory_impl_init(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(None)
}

/// A disc plays one title at a time, so every app gets the same context.
fn sc_factory_get_context(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let tc = crate::bluray::ti::shared_title_context(ctx.machine(), s)?;
    Ok(Some(Value::Ref(tc)))
}

fn sc_factory_get_contexts(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let shared = crate::bluray::ti::shared_title_context(ctx.machine(), s)?;
    let arr_cls = ctx.machine().class_id("[Ljavax/tv/service/selection/ServiceContext;");
    let elem_cls = ctx.machine().class_id(SERVICE_CONTEXT);
    let arr = bdj_vm::mem::objmodel::alloc_ref_array(
        ctx.machine().memory_mut(),
        arr_cls,
        elem_cls,
        1,
    )
    .map_err(bdj_vm::objects::heap_fault)?;
    ctx.machine().set_ref_slot(arr, 0, shared)?;
    Ok(Some(Value::Ref(arr)))
}

fn sc_event_get_context(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "ServiceContextEvent.getServiceContext")?;
    Ok(Some(Value::Ref(natutil::fget_ref(ctx.machine(), this, "source")?)))
}

fn sc_exception_init_empty(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    natutil::exception_ctor_empty(args, ctx)
}

fn sc_exception_init_msg(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    natutil::exception_ctor_msg(args, ctx)
}

fn invalid_component_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "InvalidServiceComponentException.<init>")?;
    natutil::fset(
        ctx.machine(),
        this,
        "component",
        "Ljavax/tv/locator/Locator;",
        Value::Ref(natutil::ref_arg(args, 1)),
    )?;
    Ok(None)
}

fn invalid_component_get(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "InvalidServiceComponentException.get")?;
    let loc = natutil::fget_ref(ctx.machine(), this, "component")?;
    Ok(Some(Value::Ref(loc)))
}

fn insufficient_resources_init(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(None)
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        macro_rules! reg {
            ($class:expr, $name:expr, $desc:expr, $body:expr) => {{
                let s = Arc::clone(&s);
                let body = $body;
                reg.register($class, $name, $desc, move |args, ctx| {
                    body(args, ctx, &s)
                });
            }};
        }
        reg!(SERVICE_CONTEXT_FACTORY, "getInstance", "()Ljavax/tv/service/selection/ServiceContextFactory;", sc_factory_get_instance);
        reg!(SHARED_CONTEXT_FACTORY, "<init>", "()V", sc_factory_impl_init);
        reg!(SHARED_CONTEXT_FACTORY, "getInstance", "()Ljavax/tv/service/selection/SharedContextFactory;", sc_factory_get_instance);
        reg!(SHARED_CONTEXT_FACTORY, "shutdown", "()V", sc_factory_impl_init);
        reg!(SHARED_CONTEXT_FACTORY, "createServiceContext", "()Ljavax/tv/service/selection/ServiceContext;", sc_factory_get_context);
        reg!(SHARED_CONTEXT_FACTORY, "getServiceContexts", "()[Ljavax/tv/service/selection/ServiceContext;", sc_factory_get_contexts);
        reg!(SHARED_CONTEXT_FACTORY, "getServiceContext", "(Ljavax/tv/xlet/XletContext;)Ljavax/tv/service/selection/ServiceContext;", sc_factory_get_context);
        reg!(SERVICE_CONTEXT_EVENT, "getServiceContext", "()Ljavax/tv/service/selection/ServiceContext;", sc_event_get_context);
        reg!(SERVICE_CONTEXT_EXCEPTION, "<init>", "()V", sc_exception_init_empty);
        reg!(SERVICE_CONTEXT_EXCEPTION, "<init>", "(Ljava/lang/String;)V", sc_exception_init_msg);
        reg!(INVALID_SERVICE_COMPONENT_EXCEPTION, "<init>", "(Ljavax/tv/locator/Locator;)V", invalid_component_init);
        reg!(INVALID_SERVICE_COMPONENT_EXCEPTION, "<init>", "(Ljavax/tv/locator/Locator;Ljava/lang/String;)V", invalid_component_init);
        reg!(INVALID_SERVICE_COMPONENT_EXCEPTION, "getInvalidServiceComponent", "()Ljavax/tv/locator/Locator;", invalid_component_get);
        reg!(INSUFFICIENT_RESOURCES_EXCEPTION, "<init>", "()V", insufficient_resources_init);
        reg!(INSUFFICIENT_RESOURCES_EXCEPTION, "<init>", "(Ljava/lang/String;)V", insufficient_resources_init);
    });
}

