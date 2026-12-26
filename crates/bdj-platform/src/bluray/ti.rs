//! `org.bluray.ti.selection`: the context that starts and stops titles. The titles
//! themselves are Java (`java/src/org/bluray/ti`).

use std::sync::Arc;

use bdj_corelib::emitter::{ClassBuilder, ACCESS_INTERFACE, ACCESS_NATIVE, ACCESS_PUBLIC};
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use crate::bluray::nav;
use crate::bluray::net;
use crate::natutil;
use crate::session::Session;
use crate::si;

/// `org/bluray/ti/DiscTitle`.
pub const DISC_TITLE: &str = "org/bluray/ti/DiscTitle";
pub mod selection {
    pub const TITLE_CONTEXT: &str = "org/bluray/ti/selection/TitleContext";
    /// `org/bluray/ti/selection/DiscTitleContext`.
    pub const DISC_TITLE_CONTEXT: &str = "org/bluray/ti/selection/DiscTitleContext";
}

const OBJECT: &str = "java/lang/Object";

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (selection::TITLE_CONTEXT, title_context_bytes()),
        (selection::DISC_TITLE_CONTEXT, title_context_impl_bytes()),
    ]
}

pub fn title_context_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | bdj_corelib::emitter::ACCESS_ABSTRACT,
        "start",
        "(Lorg/bluray/ti/Title;Z)V",
    );
    b.build_with_interfaces(
        selection::TITLE_CONTEXT,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[si::SERVICE_CONTEXT],
    )
}

/// The `DiscTitleContext` classfile.
pub fn title_context_impl_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "state", "I");
    b.field(
        bdj_corelib::emitter::ACCESS_PRIVATE,
        "title",
        "Lorg/bluray/ti/Title;",
    );
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "()V");
    for (name, desc) in [
        ("start", "(Lorg/bluray/ti/Title;Z)V"),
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
        b.method(nat, name, desc);
    }
    b.build_with_interfaces(
        selection::DISC_TITLE_CONTEXT,
        Some(OBJECT),
        ACCESS_PUBLIC,
        &[selection::TITLE_CONTEXT],
    )
}

const STATE_STOPPED: i32 = 0;
const STATE_STARTED: i32 = 1;
const STATE_DESTROYED: i32 = 2;

/// The title context every app shares, replaced once destroyed.
pub(crate) fn shared_title_context(
    machine: &mut Machine,
    session: &Session,
) -> Result<JRef, JavaFault> {
    if let Some(tc) = session.service_context() {
        if natutil::fget_i32(machine, tc, "state")? != STATE_DESTROYED {
            return Ok(tc);
        }
    }
    let tc = natutil::alloc(machine, selection::DISC_TITLE_CONTEXT)?;
    session.set_service_context(machine, Some(tc));
    Ok(tc)
}

/// Record on the shared context which title is running, if any.
pub(crate) fn publish_title(
    machine: &mut Machine,
    session: &Session,
    title: Option<i32>,
) -> Result<(), JavaFault> {
    let tc = shared_title_context(machine, session)?;
    let state = match title {
        Some(number) => {
            let title = natutil::alloc(machine, DISC_TITLE)?;
            natutil::fset(machine, title, "titleNum", "I", Value::Int(number))?;
            natutil::fset(machine, tc, "title", "Lorg/bluray/ti/Title;", Value::Ref(title))?;
            STATE_STARTED
        }
        None => STATE_STOPPED,
    };
    natutil::fset(machine, tc, "state", "I", Value::Int(state))?;
    session.set_title_context(machine, title.map(|_| tc));
    Ok(())
}

fn tc_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.<init>")?;
    natutil::fset(ctx.machine(), this, "state", "I", Value::Int(STATE_STOPPED))?;
    Ok(None)
}

/// The number of a `DiscTitle`; any other class is a `ClassCastException`.
fn title_num_of(ctx: &mut NativeCtx<'_>, title: JRef) -> Result<i32, JavaFault> {
    if title.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let t = ctx.machine().runtime_type_name(title)?;
    if t != DISC_TITLE {
        return Err(JavaFault::ClassCastException {
            from: Some(t),
            to: DISC_TITLE.to_string(),
        });
    }
    let n = natutil::fget_i32(ctx.machine(), title, "titleNum")?;
    Ok(n)
}

/// Queues a title switch. Without a title manager it only selects the title in the navigator.
fn tc_start(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.start")?;
    let state = natutil::fget_i32(ctx.machine(), this, "state")?;
    if state == STATE_DESTROYED {
        return Err(JavaFault::IllegalStateException {
            what: "TitleContext already destroyed".to_string(),
        });
    }
    let title = natutil::ref_arg(args, 1);
    let title_num = title_num_of(ctx, title)?;
    if s.titles_managed() {
        s.request_title(title_num, natutil::int_arg(args, 2) != 0);
        return Ok(None);
    }
    if let Some(nav) = nav(s) {
        let ok = {
            let mut n = nav.lock().expect("navigator lock poisoned");
            n.select_title(title_num)
        };
        // Must run after the navigator lock is released: listeners may access registers.
        crate::playback::drain_emissions(ctx.machine(), s, &nav);
        if !ok {
            s.log("error", selection::DISC_TITLE_CONTEXT, &format!("start: title {title_num} not selected"));
        }
    }
    natutil::fset(
        ctx.machine(),
        this,
        "title",
        "Lorg/bluray/ti/Title;",
        Value::Ref(title),
    )?;
    natutil::fset(ctx.machine(), this, "state", "I", Value::Int(STATE_STARTED))?;
    s.set_title_context(ctx.machine(), Some(this));
    Ok(None)
}

fn tc_stop(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.stop")?;
    let state = natutil::fget_i32(ctx.machine(), this, "state")?;
    if state == STATE_DESTROYED {
        return Err(JavaFault::IllegalStateException {
            what: "TitleContext already destroyed".to_string(),
        });
    }
    if s.titles_managed() {
        s.request_title_stop(false);
        return Ok(None);
    }
    if state == STATE_STARTED {
        natutil::fset(ctx.machine(), this, "state", "I", Value::Int(STATE_STOPPED))?;
        if s.title_context() == Some(this) {
            s.set_title_context(ctx.machine(), None);
        }
    }
    s.log("info", selection::DISC_TITLE_CONTEXT, "stop()");
    Ok(None)
}

fn tc_destroy(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.destroy")?;
    if s.titles_managed() && natutil::fget_i32(ctx.machine(), this, "state")? != STATE_DESTROYED {
        s.request_title_stop(true);
    }
    natutil::fset(ctx.machine(), this, "state", "I", Value::Int(STATE_DESTROYED))?;
    if s.title_context() == Some(this) {
        s.set_title_context(ctx.machine(), None);
    }
    s.log("info", selection::DISC_TITLE_CONTEXT, "destroy()");
    Ok(None)
}

fn tc_select_service(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.select")?;
    let service = natutil::ref_arg(args, 1);
    natutil::call_void(
        ctx,
        this,
        "start",
        "(Lorg/bluray/ti/Title;Z)V",
        &[Value::Ref(service), Value::Int(1)],
    )?;
    Ok(None)
}

/// Only the first locator counts.
fn tc_select_locators(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.select")?;
    let locators = natutil::ref_arg(args, 1);
    let len = ctx.machine().arr_len_of(locators)? as i32;
    if len != 1 {
        s.log("error", selection::DISC_TITLE_CONTEXT, &format!("select: {len} locators (want 1)"));
    }
    let loc = ctx.machine().ref_slot(locators, 0)?;
    let url = natutil::call_string(ctx, loc, "toExternalForm", "()Ljava/lang/String;")?;
    let Some(url) = url else {
        return Err(JavaFault::NullPointerException);
    };
    let parts = match net::parse(&url) {
        Some(p) => p,
        None => {
            natutil::raise(
                ctx,
                si::INVALID_LOCATOR_EXCEPTION,
                "(Ljavax/tv/locator/Locator;)V",
                &[Value::Ref(loc)],
            )?;
            return Ok(None);
        }
    };
    if parts.title < 0 {
        natutil::raise(
            ctx,
            si::INVALID_LOCATOR_EXCEPTION,
            "(Ljavax/tv/locator/Locator;)V",
            &[Value::Ref(loc)],
        )?;
        return Ok(None);
    }
    let title = natutil::alloc(ctx.machine(), DISC_TITLE)?;
    natutil::call_void(ctx, title, "<init>", "(I)V", &[Value::Int(parts.title)])?;
    natutil::call_void(
        ctx,
        this,
        "start",
        "(Lorg/bluray/ti/Title;Z)V",
        &[Value::Ref(title), Value::Int(1)],
    )?;
    Ok(None)
}

fn tc_get_service(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.getService")?;
    let t = natutil::fget_ref(ctx.machine(), this, "title")?;
    Ok(Some(Value::Ref(t)))
}

fn tc_get_handlers(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let _this = natutil::recv(args, "getServiceContentHandlers")?;
    // Never null, even without a player: menus read the array's length unchecked.
    let players = s.players();
    s.log(
        "info",
        selection::DISC_TITLE_CONTEXT,
        &format!("getServiceContentHandlers: {} player(s)", players.len()),
    );
    let arr_cls = ctx
        .machine()
        .class_id("[Ljavax/tv/service/selection/ServiceContentHandler;");
    let elem_cls = ctx
        .machine()
        .class_id("javax/tv/service/selection/ServiceContentHandler");
    let arr = bdj_vm::mem::objmodel::alloc_ref_array(
        ctx.machine().memory_mut(),
        arr_cls,
        elem_cls,
        players.len() as i32,
    )
    .map_err(bdj_vm::objects::heap_fault)?;
    for (i, p) in players.iter().enumerate() {
        ctx.machine().set_ref_slot(arr, i as u32, *p)?;
    }
    Ok(Some(Value::Ref(arr)))
}

fn tc_add_listener(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.addListener")?;
    s.add_listener(ctx.machine(), this, natutil::ref_arg(args, 1));
    Ok(None)
}

fn tc_remove_listener(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "DiscTitleContext.removeListener")?;
    s.remove_listener(this, natutil::ref_arg(args, 1));
    let _ = ctx;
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
        reg!(selection::DISC_TITLE_CONTEXT, "<init>", "()V", tc_init);
        reg!(selection::DISC_TITLE_CONTEXT, "start", "(Lorg/bluray/ti/Title;Z)V", tc_start);
        reg!(selection::DISC_TITLE_CONTEXT, "stop", "()V", tc_stop);
        reg!(selection::DISC_TITLE_CONTEXT, "destroy", "()V", tc_destroy);
        reg!(selection::DISC_TITLE_CONTEXT, "select", "(Ljavax/tv/service/Service;)V", tc_select_service);
        reg!(selection::DISC_TITLE_CONTEXT, "select", "([Ljavax/tv/locator/Locator;)V", tc_select_locators);
        reg!(selection::DISC_TITLE_CONTEXT, "getServiceContentHandlers", "()[Ljavax/tv/service/selection/ServiceContentHandler;", tc_get_handlers);
        reg!(selection::DISC_TITLE_CONTEXT, "getService", "()Ljavax/tv/service/Service;", tc_get_service);
        reg!(selection::DISC_TITLE_CONTEXT, "addListener", "(Ljavax/tv/service/selection/ServiceContextListener;)V", tc_add_listener);
        reg!(selection::DISC_TITLE_CONTEXT, "removeListener", "(Ljavax/tv/service/selection/ServiceContextListener;)V", tc_remove_listener);
    });
}