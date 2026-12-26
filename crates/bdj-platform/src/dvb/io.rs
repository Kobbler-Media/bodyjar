//! `org.dvb.io.persistent.File`: a `java.io.File` whose names resolve below the
//! persistent store's root.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, JavaFault, Value};

use crate::bluray::vfs::{resolve_store_path, PERSISTENT_ROOT};
use crate::session::Session;
use crate::natutil;

pub const PERSISTENT_FILE: &str = "org/dvb/io/persistent/File";
const JAVA_IO_FILE: &str = "java/io/File";

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (PERSISTENT_FILE, persistent_file_bytes()),
    ]
}

/// Its constructor resolves the name and passes the result to `java.io.File`.
pub fn persistent_file_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL | ACCESS_NATIVE;
    b.method(
        nat_static,
        "resolveName",
        "(Ljava/lang/String;)Ljava/lang/String;",
    );
    // The verifier allows a static call before the superclass constructor.
    let file_init = b.methodref(JAVA_IO_FILE, "<init>", "(Ljava/lang/String;)V");
    let resolve = b.methodref(
        PERSISTENT_FILE,
        "resolveName",
        "(Ljava/lang/String;)Ljava/lang/String;",
    );
    let mut init = crate::codegen::Body::new();
    init.aload_1().invokestatic(resolve).astore_2();
    init.aload_0().aload_2().invokespecial(file_init).ret();
    b.method_with_code(
        ACCESS_PUBLIC,
        "<init>",
        "(Ljava/lang/String;)V",
        init.build(2, 3),
    );
    b.build(PERSISTENT_FILE, Some(JAVA_IO_FILE), ACCESS_PUBLIC)
}

fn resolve_name(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let name = natutil::string_arg(ctx.machine(), args.first())?;
    let Some(name) = name else {
        return Err(JavaFault::NullPointerException);
    };
    crate::policy::check_storage_root(s, PERSISTENT_ROOT)?;
    let abs = resolve_store_path(PERSISTENT_ROOT, &name)?;
    let obj = ctx.intern_string(&abs)?;
    Ok(Some(Value::Ref(obj)))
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
        reg!(PERSISTENT_FILE, "resolveName", "(Ljava/lang/String;)Ljava/lang/String;", resolve_name);
    });
}