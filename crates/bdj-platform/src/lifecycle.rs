//! Loads applications, drives their lifecycle and shuts the platform down.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{Machine, Value, VmError};

use crate::navigator::BdjEvent;
use crate::session::{CtxRecord, Session, BdjError};
use crate::app::{self, CONTEXT, QUEUE, RUNNER};
use crate::natutil::alloc;

#[derive(Clone, Debug)]
pub struct AppSpec {
    pub oid: u32,
    pub aid: u32,
    /// The Xlet class as an internal name.
    pub xlet_class: String,
    /// The directory the application sees as its home.
    pub home: String,
    pub args: Vec<String>,
    /// The classloader scope holding the app's classes; `None` is the root scope, which every app
    /// shares.
    pub scope: Option<ScopeId>,
}

/// `call_method` reports a void result as an error ending in "returned void"; that is success here.
pub(crate) fn call_void(
    machine: &mut Machine,
    target: JRef,
    name: &str,
    desc: &str,
    args: &[Value],
) -> Result<(), VmError> {
    match machine.call_method(target, name, desc, args) {
        Ok(_) => Ok(()),
        Err(VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError { what }))
            if what.ends_with("returned void") =>
        {
            Ok(())
        }
        Err(e) => Err(e),
    }
}

pub(crate) fn static_ref(
    machine: &mut Machine,
    class: &str,
    name: &str,
    desc: &str,
    args: &[Value],
) -> Result<JRef, VmError> {
    match machine.invoke_static(class, name, desc, args)? {
        Some(Value::Ref(r)) => Ok(r),
        other => Err(VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError {
            what: format!("{class}.{name} returned {other:?}, expected a reference"),
        })),
    }
}

/// Threads find their app by group name, and an app that refused to stop may still hold the name
/// its successor with the same id would take.
fn free_group_name(session: &Session, spec: &AppSpec) -> String {
    let name = CtxRecord::group_name_for(spec.oid, spec.aid);
    let taken = |name: &str| session.context_by_group(name).is_some();
    if !taken(&name) {
        return name;
    }
    (2..)
        .map(|n| format!("{name}#{n}"))
        .find(|candidate| !taken(candidate))
        .expect("an unbounded range has a free name")
}

/// Creates an application's thread group, callback queues, context and proxy; returns the context.
/// The Xlet itself is not started. Fails when the permission request file is malformed.
pub fn load(machine: &mut Machine, session: &Session, spec: &AppSpec) -> Result<JRef, VmError> {
    let scope = spec.scope.unwrap_or(ScopeId::ROOT);
    let group_name = free_group_name(session, spec);
    machine.set_xlet_home_for_group(group_name.clone(), spec.home.clone());

    let group_name_obj = machine.new_string_obj(&group_name)?;
    let group = alloc(machine, "java/lang/ThreadGroup").map_err(VmError::Java)?;
    let group = machine.globalize(group)?;
    call_void(machine, group, "<init>", "(Ljava/lang/String;)V", &[Value::Ref(group_name_obj)])?;

    let mut queues = Vec::with_capacity(4);
    for name in ["Callback", "Media", "UserEvent", crate::gui::queue::THREAD_NAME] {
        let name = machine.new_string_obj(name)?;
        let queue = static_ref(
            machine,
            QUEUE,
            "create",
            "(Ljava/lang/ThreadGroup;Ljava/lang/String;)Lorg/bodyjar/CallbackQueue;",
            &[Value::Ref(group), Value::Ref(name)],
        )?;
        queues.push(machine.globalize(queue)?);
    }

    let ctx = alloc(machine, CONTEXT).map_err(VmError::Java)?;
    let ctx = machine.globalize(ctx)?;
    session.insert_context(
        machine,
        ctx,
        CtxRecord {
            oid: spec.oid,
            aid: spec.aid,
            group_name: group_name.clone(),
            home: spec.home.clone(),
            xlet_class: spec.xlet_class.clone(),
            args: spec.args.clone(),
            scope,
            signature: crate::signing::SignatureStatus::Unsigned,
            prf: Vec::new(),
            released: false,
            callback_q: queues[0],
            media_q: queues[1],
            user_q: queues[2],
            awt_q: queues[3],
            group,
            proxy: None,
            tv_timer: None,
            globals: vec![ctx, group, queues[0], queues[1], queues[2], queues[3]],
        },
    );

    let prf = crate::permissions::load_prf(session, &spec.home).map_err(|e| {
        VmError::Java(bdj_vm::JavaFault::IllegalStateException {
            what: e.to_string(),
        })
    })?;
    session.set_prf(ctx, prf);

    let proxy = static_ref(
        machine,
        RUNNER,
        "create",
        "(Lorg/bodyjar/AppContext;Ljava/lang/ThreadGroup;)Lorg/bodyjar/XletRunner;",
        &[Value::Ref(ctx), Value::Ref(group)],
    )?;
    let proxy = machine.globalize(proxy)?;
    session.set_proxy(ctx, proxy);

    Ok(ctx)
}

fn proxy_of(session: &Session, ctx: JRef, what: &str) -> Result<JRef, VmError> {
    session
        .context(ctx)
        .and_then(|r| r.proxy)
        .ok_or(VmError::Java(bdj_vm::JavaFault::IllegalStateException {
            what: format!("{what}: context {ctx} has no proxy"),
        }))
}

/// Loads the Xlet and calls `initXlet`; it ends up paused.
pub fn init(machine: &mut Machine, session: &Session, ctx: JRef) -> Result<(), VmError> {
    let proxy = proxy_of(session, ctx, "init")?;
    call_void(machine, proxy, "init", "()V", &[])
}

pub fn start(machine: &mut Machine, session: &Session, ctx: JRef) -> Result<(), VmError> {
    let proxy = proxy_of(session, ctx, "start")?;
    call_void(machine, proxy, "start", "()V", &[])
}

pub fn start_with_args(
    machine: &mut Machine,
    session: &Session,
    ctx: JRef,
    args: &[String],
) -> Result<(), VmError> {
    let proxy = proxy_of(session, ctx, "start")?;
    let arr_cls = machine.class_id("[Ljava/lang/String;");
    let elem_cls = machine.class_id("java/lang/String");
    let arr = bdj_vm::mem::objmodel::alloc_ref_array(
        machine.memory_mut(),
        arr_cls,
        elem_cls,
        args.len() as i32,
    )
    .map_err(|e| VmError::Java(bdj_vm::objects::heap_fault(e)))?;
    for (i, a) in args.iter().enumerate() {
        let s = machine.new_string_obj(a)?;
        machine
            .set_ref_slot(arr, i as u32, s)
            .map_err(VmError::Java)?;
    }
    call_void(
        machine,
        proxy,
        "start",
        "([Ljava/lang/String;)V",
        &[Value::Ref(arr)],
    )
}

pub fn pause(machine: &mut Machine, session: &Session, ctx: JRef) -> Result<(), VmError> {
    let proxy = proxy_of(session, ctx, "pause")?;
    call_void(machine, proxy, "pause", "()V", &[])
}

/// Calls `startXlet` on a paused Xlet.
pub fn resume(machine: &mut Machine, session: &Session, ctx: JRef) -> Result<(), VmError> {
    let proxy = proxy_of(session, ctx, "resume")?;
    call_void(machine, proxy, "resume", "()V", &[])
}

pub fn notify_destroyed(machine: &mut Machine, _session: &Session, ctx: JRef) -> Result<(), VmError> {
    call_void(machine, ctx, "notifyDestroyed", "()V", &[])
}

/// The proxy's state; see `state_name`.
pub fn proxy_state(machine: &mut Machine, session: &Session, ctx: JRef) -> Result<i32, VmError> {
    let proxy = proxy_of(session, ctx, "proxy_state")?;
    match machine.call_method(proxy, "getState", "()I", &[])? {
        Value::Int(i) => Ok(i),
        other => Err(VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError {
            what: format!("getState returned {other:?}"),
        })),
    }
}

pub fn state_name(state: i32) -> &'static str {
    match state {
        0 => "STARTED",
        1 => "DESTROYED",
        2 => "NOT_LOADED",
        3 => "PAUSED",
        5 => "LOADED",
        8 => "INVALID",
        _ => "unknown",
    }
}

/// The proxy's state and what the xlet threw last.
pub fn failure_detail(machine: &mut Machine, session: &Session, ctx: JRef) -> String {
    let state = match proxy_state(machine, session, ctx) {
        Ok(state) => format!("xlet state {state} ({})", state_name(state)),
        Err(e) => return format!("the xlet's state could not be read: {e}"),
    };
    let thrown = proxy_of(session, ctx, "failure").and_then(|proxy| {
        match machine.call_method(proxy, "failure", "()Ljava/lang/String;", &[])? {
            Value::Ref(text) if !text.is_null() => {
                let units = machine.str_units_of(text).map_err(VmError::Java)?;
                Ok(format!("; it threw {}", bdj_vm::objects::str_from_utf16(&units)))
            }
            _ => Ok(String::new()),
        }
    });
    state + &thrown.unwrap_or_else(|e| format!("; what it threw could not be read: {e}"))
}

/// Stops an application and frees its context. A stop that times out fails and leaves the context
/// in place; a failed `destroyXlet` is reported after the cleanup.
pub fn release(machine: &mut Machine, session: &Session, ctx: JRef) -> Result<(), VmError> {
    let rec = session.context(ctx).ok_or(VmError::Java(
        bdj_vm::JavaFault::IllegalStateException {
            what: format!("release: no live context for {ctx}"),
        },
    ))?;
    if let Some(proxy) = rec.proxy {
        // `stop` returns 1 for success, 0 for a failed destroy and -1 for a timeout. After a
        // timeout `destroyXlet` may still be running, so its context has to stay.
        const TIMEOUT_MS: i64 = 5000;
        let stop_status = match machine.call_method(
            proxy,
            "stop",
            "(ZJ)I",
            &[Value::Int(1), Value::Long(TIMEOUT_MS)],
        )? {
            Value::Int(status) => status,
            other => {
                return Err(VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError {
                    what: format!("stop returned {other:?}, expected an int status"),
                }))
            }
        };
        if stop_status == -1 {
            return Err(VmError::Java(bdj_vm::JavaFault::IllegalStateException {
                what: format!("stop timed out after {TIMEOUT_MS} ms"),
            }));
        }
        if stop_status != 0 && stop_status != 1 {
            return Err(VmError::Java(bdj_vm::JavaFault::IllegalStateException {
                what: format!("stop returned unknown status {stop_status}"),
            }));
        }
        let detail = (stop_status == 0).then(|| failure_detail(machine, session, ctx));
        call_void(machine, proxy, "close", "()V", &[])?;
        app::context::release(machine, session, ctx)?;
        if stop_status == 0 {
            return Err(VmError::Java(bdj_vm::JavaFault::IllegalStateException {
                what: format!("destroy failed: {}", detail.unwrap_or_default()),
            }));
        }
    }
    if rec.proxy.is_none() {
        app::context::release(machine, session, ctx)?;
    }
    Ok(())
}

/// Loads every pending application without starting any; true when there was at least one.
pub fn process_start(
    machine: &mut Machine,
    session: &Session,
    pending: &[AppSpec],
) -> Result<bool, VmError> {
    let mut loaded = false;
    for spec in pending {
        load(machine, session, spec)?;
        loaded = true;
    }
    Ok(loaded)
}

/// Passes a player event on to the platform. Fails on an unknown handle or event code.
pub fn process_event(
    machine: &mut Machine,
    session: &Session,
    handle: i64,
    ev: u32,
    param: i32,
    pending: &[AppSpec],
) -> Result<bool, BdjError> {
    let _nav = session.navigator(handle)?;
    let event = BdjEvent::from_wire(ev).ok_or(BdjError::InvalidEvent(ev))?;
    machine.local_frame(|machine| crate::dispatch::route(machine, session, event, param, pending))
}

/// Releases every application and closes the platform. One failure does not stop the rest; the
/// first error is returned. The session is marked closed even after a panic.
pub fn shutdown(machine: &mut Machine, session: &Session) -> Result<(), BdjError> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut first_error = None;
        for ctx in session.load_order() {
            if let Err(e) = release(machine, session, ctx) {
                let error = BdjError::Java(e.to_string());
                session.log(
                    "error",
                    "bdj",
                    &format!("shutdown release({ctx}) failed: {error}"),
                );
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
        crate::havi::effect::shutdown(machine, session);
        crate::gui::shutdown(session);
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }));
    session.set_closed(true);
    match result {
        Ok(result) => result,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

/// The classfiles of all families.
pub fn platform_classes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = crate::util_tv::classes();
    out.extend(crate::si::classes());
    out.extend(crate::tv::classes());
    out.extend(crate::davic::classes());
    out.extend(crate::dvb::classes());
    out.extend(crate::bluray::classes());
    out.extend(crate::bdplus::classes());
    out.extend(crate::awt::classes());
    out.extend(crate::havi::classes());
    out.extend(crate::stubs::classes());
    out.extend(crate::titles::classes());
    out.extend(crate::compiled::classes());
    out
}

pub fn register_natives(machine: &mut Machine, session: Arc<Session>) {
    app::register(machine, Arc::clone(&session));
    crate::titles::register(machine, Arc::clone(&session));
    crate::util_tv::register(machine, Arc::clone(&session));
    crate::si::register(machine, Arc::clone(&session));
    crate::tv::register(machine, &session);
    crate::davic::register(machine, Arc::clone(&session));
    crate::dvb::register(machine, Arc::clone(&session));
    crate::bluray::register(machine, Arc::clone(&session));
    crate::bluray::system::register(machine, Arc::clone(&session));
    crate::bdplus::register(machine, Arc::clone(&session));
    crate::awt::register(machine, &session);
    crate::havi::register(machine, &session);
    crate::policy::register(machine, Arc::clone(&session));
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::harness::Harness;
    use crate::MockNavigator;

    fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
        vec![
            (
                "basics/LifecycleXlet",
                include_bytes!("../tests/basics/classes/basics/LifecycleXlet.class").to_vec(),
            ),
            (
                "basics/LifecycleXlet$1",
                include_bytes!("../tests/basics/classes/basics/LifecycleXlet$1.class").to_vec(),
            ),
            (
                "basics/LifecycleXlet$2",
                include_bytes!("../tests/basics/classes/basics/LifecycleXlet$2.class").to_vec(),
            ),
        ]
    }

    fn spec(aid: u32) -> AppSpec {
        AppSpec {
            oid: 0x1234,
            aid,
            xlet_class: "basics/LifecycleXlet".to_string(),
            home: "/bd/home".to_string(),
            args: Vec::new(),
            scope: None,
        }
    }

    #[test]
    fn shutdown_release_failure_is_best_effort_and_closes_the_session() {
        let mut h = Harness::new(fixture_classes());
        let nav = Arc::new(Mutex::new(MockNavigator::new()));
        let _handle = h.open(nav);
        let bad = h.load_app(&spec(1));
        let good = h.load_app(&spec(2));
        let bad_proxy = h
            .session
            .context(bad)
            .and_then(|record| record.proxy)
            .expect("the loaded app has a proxy");

        // A null proxy makes the first release fail before its context is torn down.
        h.session.set_proxy(bad, JRef::NULL);
        let result = h.shutdown();
        let closed = h.session.closed();
        let good_released = h.session.context(good).is_none();
        let bad_released = h.session.context(bad).is_none();

        // Repair and shut down again before asserting, so that a failure leaves no proxy threads
        // behind.
        h.session.set_proxy(bad, bad_proxy);
        let retry = h.shutdown();

        assert!(result.is_err(), "the injected release fault was lost");
        assert!(closed, "shutdown returned before marking the session closed");
        assert!(good_released, "one release fault abandoned the other app");
        assert!(!bad_released, "the faulting context was incorrectly removed");
        assert!(retry.is_ok(), "the restored context could not be retried");
    }
}
