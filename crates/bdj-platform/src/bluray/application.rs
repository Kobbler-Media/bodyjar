//! `org.bluray.application.ApplicationControl`, whose methods only log that they are not
//! implemented.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use crate::session::Session;

const OBJECT: &str = "java/lang/Object";

pub const APPLICATION_CONTROL: &str = "org/bluray/application/ApplicationControl";

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(APPLICATION_CONTROL, application_control_bytes())]
}

pub fn application_control_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL | ACCESS_NATIVE;
    b.method(
        nat_static,
        "createApplicationControl",
        "(III)V",
    );
    b.method(
        nat_static,
        "destroyApplicationControl",
        "(III)V",
    );
    b.method(nat_static, "setXletControl", "(II)V");
    b.build(APPLICATION_CONTROL, Some(OBJECT), ACCESS_PUBLIC)
}

fn no_op(
    args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    s: &Session,
    name: &str,
) -> Result<Option<Value>, JavaFault> {
    // Static natives have no receiver, so the first parameter is `args[0]`.
    let oid = match args.first() {
        Some(Value::Int(i)) => *i,
        _ => 0,
    };
    let aid = match args.get(1) {
        Some(Value::Int(i)) => *i,
        _ => 0,
    };
    s.log(
        "error",
        APPLICATION_CONTROL,
        &format!(
            "{name}({oid:#x},{aid:#x}): not implemented"
        ),
    );
    Ok(None)
}

fn create_control(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    no_op(args, ctx, s, "createApplicationControl")
}
fn destroy_control(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    no_op(args, ctx, s, "destroyApplicationControl")
}
fn set_xlet_control(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    no_op(args, ctx, s, "setXletControl")
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        let (s1, s2, s3) = (Arc::clone(&s), Arc::clone(&s), Arc::clone(&s));
        reg.register(
            APPLICATION_CONTROL,
            "createApplicationControl",
            "(III)V",
            move |args, ctx| create_control(args, ctx, &s1),
        );
        reg.register(
            APPLICATION_CONTROL,
            "destroyApplicationControl",
            "(III)V",
            move |args, ctx| destroy_control(args, ctx, &s2),
        );
        reg.register(
            APPLICATION_CONTROL,
            "setXletControl",
            "(II)V",
            move |args, ctx| set_xlet_control(args, ctx, &s3),
        );
    });
}