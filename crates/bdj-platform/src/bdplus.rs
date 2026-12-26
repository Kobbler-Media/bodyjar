//! `org.bluray.bdplus.Status`: BD+ messages through PSR 102, 103 and 104. No BD+ decryption happens
//! here.

use std::sync::Arc;

use bdj_corelib::emitter::{ClassBuilder, ACCESS_INTERFACE, ACCESS_NATIVE, ACCESS_PUBLIC};
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use crate::natutil;
use crate::navigator::Reg;
use crate::session::Session;

pub const STATUS: &str = "org/bluray/bdplus/Status";
pub const STATUS_LISTENER: &str = "org/bluray/bdplus/StatusListener";

const OBJECT: &str = "java/lang/Object";
const EVENT_LISTENER: &str = "java/util/EventListener";

const PSR_STATUS_SEND: i32 = 103;
const PSR_STATUS_GET_SET: i32 = 104;

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(STATUS, status_bytes()), (STATUS_LISTENER, status_listener_bytes())]
}

pub fn status_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    let nat_static = bdj_corelib::emitter::ACCESS_PUBLIC
        | bdj_corelib::emitter::ACCESS_STATIC
        | ACCESS_NATIVE;
    b.method(nat_static, "getInstance", "()Lorg/bluray/bdplus/Status;");
    b.method(nat_static, "shutdown", "()V");
    b.method(nat, "addListener", "(Lorg/bluray/bdplus/StatusListener;)V");
    b.method(nat, "removeListener", "(Lorg/bluray/bdplus/StatusListener;)V");
    b.method(nat, "get", "()I");
    b.method(nat, "set", "(I)V");
    b.method(nat, "send", "(I)V");
    b.method(nat, "receive", "(I)V");
    b.build(STATUS, Some(OBJECT), ACCESS_PUBLIC)
}

pub fn status_listener_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        bdj_corelib::emitter::ACCESS_PUBLIC | bdj_corelib::emitter::ACCESS_ABSTRACT,
        "receive",
        "(I)V",
    );
    b.build_with_interfaces(
        STATUS_LISTENER,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[EVENT_LISTENER],
    )
}

fn status_get_instance(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    if let Some(st) = s.status() {
        return Ok(Some(Value::Ref(st)));
    }
    let st = natutil::alloc(ctx.machine(), STATUS)?;
    s.set_status(ctx.machine(), Some(st));
    Ok(Some(Value::Ref(st)))
}

fn status_shutdown(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    for (_, listener) in s.status_records() {
        s.remove_status_record(listener);
    }
    s.set_status(ctx.machine(), None);
    Ok(None)
}

/// The listener belongs to the calling thread's context; without one it is refused and logged.
fn status_add_listener(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let listener = natutil::ref_arg(args, 1);
    let group = match ctx.machine().thread_table().current() {
        Some(rec) => rec.group(),
        None => {
            s.log("error", STATUS, "addListener: no context (wrong thread?)");
            return Ok(None);
        }
    };
    match s.context_by_group(&group) {
        Some(c) => {
            s.add_status_record(ctx.machine(), c, listener);
            Ok(None)
        }
        None => {
            s.log("error", STATUS, "addListener: no context (wrong thread?)");
            Ok(None)
        }
    }
}

fn status_remove_listener(
    args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    s.remove_status_record(natutil::ref_arg(args, 1));
    Ok(None)
}

/// Read PSR `num`, or write it when there is a `value`.
fn status_reg(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
    num: i32,
    value: Option<i32>,
) -> Result<Option<Value>, JavaFault> {
    let nav = match s.primary_nav().and_then(|h| s.navigator(h).ok()) {
        Some(nav) => nav,
        None => {
            s.log("error", STATUS, "no navigator");
            return Ok(Some(Value::Int(0)));
        }
    };
    match value {
        Some(v) => {
            let merged = nav
                .lock()
                .expect("navigator lock poisoned")
                .write_reg(Reg::Psr, num, v, u32::MAX);
            // Must run after the navigator lock is released: listeners may access registers.
            crate::playback::drain_emissions(ctx.machine(), s, &nav);
            Ok(Some(Value::Int(merged)))
        }
        None => Ok(Some(Value::Int(nav.lock().expect("navigator lock poisoned").read_reg(Reg::Psr, num)))),
    }
}

fn status_get(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    status_reg(args, ctx, s, PSR_STATUS_GET_SET, None)
}

fn status_set(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    status_reg(args, ctx, s, PSR_STATUS_GET_SET, Some(natutil::int_arg(args, 1)))
}

fn status_send(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    status_reg(args, ctx, s, PSR_STATUS_SEND, Some(natutil::int_arg(args, 1)))
}

fn status_receive(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    receive(ctx.machine(), s, natutil::int_arg(args, 1))?;
    Ok(None)
}

/// Send a PSR 102 value to every listener and return how many got it. Listeners of a released
/// context are dropped.
pub fn receive(machine: &mut Machine, s: &Session, data: i32) -> Result<usize, JavaFault> {
    let records = s.status_records();
    // One listener may unregister another.
    records.iter().for_each(|(_, listener)| _ = machine.keep_local(*listener));
    let mut delivered = 0;
    for (owner, listener) in records {
        let alive = match s.context(owner) {
            Some(rec) => !rec.released,
            None => false,
        };
        if !alive {
            s.remove_status_record(listener);
            continue;
        }
        match machine.call_method(listener, "receive", "(I)V", &[Value::Int(data)]) {
            Ok(_) => {}
            // The VM reports a `void` return through `call_method` as this error.
            Err(bdj_vm::VmError::Java(JavaFault::IncompatibleClassChangeError { what }))
                if what.ends_with("returned void") => {}
            Err(e) => {
                return Err(e.into())
            }
        }
        delivered += 1;
    }
    Ok(delivered)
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
        reg!(STATUS, "getInstance", "()Lorg/bluray/bdplus/Status;", status_get_instance);
        reg!(STATUS, "shutdown", "()V", status_shutdown);
        reg!(STATUS, "addListener", "(Lorg/bluray/bdplus/StatusListener;)V", status_add_listener);
        reg!(STATUS, "removeListener", "(Lorg/bluray/bdplus/StatusListener;)V", status_remove_listener);
        reg!(STATUS, "get", "()I", status_get);
        reg!(STATUS, "set", "(I)V", status_set);
        reg!(STATUS, "send", "(I)V", status_send);
        reg!(STATUS, "receive", "(I)V", status_receive);
    });
}