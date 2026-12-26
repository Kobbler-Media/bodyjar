//! `org.davic.mpeg`: `NotAuthorizedException` and its interface.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ConstVal, ACCESS_ABSTRACT, ACCESS_FINAL, ACCESS_INTERFACE, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::mem::JRef;
use bdj_vm::{Machine, Value, JavaFault};

use crate::session::Session;

pub const NOT_AUTHORIZED_INTERFACE: &str = "org/davic/mpeg/NotAuthorizedInterface";
pub const NOT_AUTHORIZED_EXCEPTION: &str = "org/davic/mpeg/NotAuthorizedException";

const OBJECT: &str = "java/lang/Object";

pub fn not_authorized_interface_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, v) in [
        ("POSSIBLE_UNDER_CONDITIONS", 0),
        ("NOT_POSSIBLE", 1),
        ("COMMERCIAL_DIALOG", 1),
        ("MATURITY_RATING_DIALOG", 2),
        ("TECHNICAL_DIALOG", 3),
        ("FREE_PREVIEW_DIALOG", 4),
        ("NO_ENTITLEMENT", 1),
        ("MATURITY_RATING", 2),
        ("TECHNICAL", 3),
        ("GEOGRAPHICAL_BLACKOUT", 4),
        ("OTHER", 5),
        ("SERVICE", 0),
        ("ELEMENTARY_STREAM", 1),
    ] {
        b.field_const(
            ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL,
            name,
            "I",
            ConstVal::Int(v),
        );
    }
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "getType",
        "()I",
    );
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "getReason",
        "(I)[I",
    );
    b.build_with_interfaces(
        NOT_AUTHORIZED_INTERFACE,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[],
    )
}

pub fn not_authorized_exception_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "()V");
    b.method(nat, "<init>", "(Ljava/lang/String;)V");
    b.method(nat, "getReason", "(I)[I");
    b.method(nat, "getType", "()I");
    b.build_with_interfaces(
        NOT_AUTHORIZED_EXCEPTION,
        Some("java/lang/Exception"),
        ACCESS_PUBLIC,
        &[NOT_AUTHORIZED_INTERFACE],
    )
}

fn na_exception_init_empty(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    crate::natutil::exception_ctor_empty(args, ctx)
}

fn na_exception_init_msg(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    crate::natutil::exception_ctor_msg(args, ctx)
}

/// libbluray also returns null.
fn na_get_reason(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Ref(JRef::NULL)))
}

/// `POSSIBLE_UNDER_CONDITIONS`, as in libbluray.
fn na_get_type(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Int(0)))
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
        reg!(NOT_AUTHORIZED_EXCEPTION, "<init>", "()V", na_exception_init_empty);
        reg!(NOT_AUTHORIZED_EXCEPTION, "<init>", "(Ljava/lang/String;)V", na_exception_init_msg);
        reg!(NOT_AUTHORIZED_EXCEPTION, "getReason", "(I)[I", na_get_reason);
        reg!(NOT_AUTHORIZED_EXCEPTION, "getType", "()I", na_get_type);
    });
}