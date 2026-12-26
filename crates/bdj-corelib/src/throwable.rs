//! The `Throwable` hierarchy: class files and natives.
//!
//! A throwable whose cause was never set holds itself in `cause`, as in the JDK.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::collections::str_units as string_units;
use crate::emitter::{
    ClassBuilder,
    ACCESS_ABSTRACT,
    ACCESS_INTERFACE,
    ACCESS_NATIVE,
    ACCESS_PRIVATE,
    ACCESS_PUBLIC,
};

/// Not private: `ThrowableExt` reads the field that has this flag.
const ACC_TRANSIENT: u16 = 0x0080;

pub const THROWABLE: &str = "java/lang/Throwable";
/// Name and descriptor of the field where the VM writes a fault's message.
pub const MESSAGE_FIELD: (&str, &str) = ("message", "Ljava/lang/String;");
pub const CAUSE_DESC: &str = "Ljava/lang/Throwable;";

struct ExcSpec {
    name: &'static str,
    super_name: &'static str,
    abstract_class: bool,
    interfaces: &'static [&'static str],
    /// Constructor shapes, as named in `ctor_desc`.
    ctors: &'static [&'static str],
}

const SPECS: &[ExcSpec] = &[
    ExcSpec {
        name: THROWABLE,
        super_name: "java/lang/Object",
        abstract_class: false,
        interfaces: &["java/io/Serializable"],
        ctors: &["empty", "msg", "cause", "msgCause"],
    },
    ExcSpec {
        name: "java/lang/Error",
        super_name: THROWABLE,
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/lang/VirtualMachineError",
        super_name: "java/lang/Error",
        abstract_class: true,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/StackOverflowError",
        super_name: "java/lang/VirtualMachineError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/OutOfMemoryError",
        super_name: "java/lang/VirtualMachineError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/LinkageError",
        super_name: "java/lang/Error",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/IncompatibleClassChangeError",
        super_name: "java/lang/LinkageError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/ClassFormatError",
        super_name: "java/lang/LinkageError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/VerifyError",
        super_name: "java/lang/LinkageError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/NoClassDefFoundError",
        super_name: "java/lang/LinkageError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/UnsatisfiedLinkError",
        super_name: "java/lang/LinkageError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/InstantiationError",
        super_name: "java/lang/IncompatibleClassChangeError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/NoSuchFieldError",
        super_name: "java/lang/IncompatibleClassChangeError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/NoSuchMethodError",
        super_name: "java/lang/IncompatibleClassChangeError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/IllegalAccessError",
        super_name: "java/lang/IncompatibleClassChangeError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/AbstractMethodError",
        super_name: "java/lang/IncompatibleClassChangeError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/Exception",
        super_name: THROWABLE,
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/lang/InstantiationException",
        super_name: "java/lang/ReflectiveOperationException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/ReflectiveOperationException",
        super_name: "java/lang/Exception",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/lang/ClassNotFoundException",
        super_name: "java/lang/ReflectiveOperationException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause"],
    },
    ExcSpec {
        name: "java/lang/InterruptedException",
        super_name: "java/lang/Exception",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/RuntimeException",
        super_name: "java/lang/Exception",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/lang/IndexOutOfBoundsException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/ArrayIndexOutOfBoundsException",
        super_name: "java/lang/IndexOutOfBoundsException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "arrayIndex"],
    },
    ExcSpec {
        name: "java/lang/StringIndexOutOfBoundsException",
        super_name: "java/lang/IndexOutOfBoundsException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "stringIndex"],
    },
    ExcSpec {
        name: "java/lang/ArithmeticException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/ArrayStoreException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/NegativeArraySizeException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/ClassCastException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/NullPointerException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/IllegalArgumentException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/lang/NumberFormatException",
        super_name: "java/lang/IllegalArgumentException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/IllegalStateException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/lang/IllegalThreadStateException",
        super_name: "java/lang/IllegalArgumentException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/IllegalMonitorStateException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/UnsupportedOperationException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/util/NoSuchElementException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/util/ConcurrentModificationException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/SecurityException",
        super_name: "java/lang/RuntimeException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/io/IOException",
        super_name: "java/lang/Exception",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg", "msgCause", "cause"],
    },
    ExcSpec {
        name: "java/io/FileNotFoundException",
        super_name: "java/io/IOException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/io/InterruptedIOException",
        super_name: "java/io/IOException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/io/ObjectStreamException",
        super_name: "java/io/IOException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/io/EOFException",
        super_name: "java/io/IOException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/io/UTFDataFormatException",
        super_name: "java/io/IOException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/io/InvalidObjectException",
        super_name: "java/io/ObjectStreamException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/CloneNotSupportedException",
        super_name: "java/lang/Exception",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/IllegalAccessException",
        super_name: "java/lang/ReflectiveOperationException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/NoSuchMethodException",
        super_name: "java/lang/ReflectiveOperationException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/NoSuchFieldException",
        super_name: "java/lang/ReflectiveOperationException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/UnsupportedClassVersionError",
        super_name: "java/lang/ClassFormatError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/ClassCircularityError",
        super_name: "java/lang/LinkageError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/InternalError",
        super_name: "java/lang/VirtualMachineError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/lang/UnknownError",
        super_name: "java/lang/VirtualMachineError",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/io/UnsupportedEncodingException",
        super_name: "java/io/IOException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
    ExcSpec {
        name: "java/io/SyncFailedException",
        super_name: "java/io/IOException",
        abstract_class: false,
        interfaces: &[],
        ctors: &["empty", "msg"],
    },
];

/// The interfaces without methods that every array implements.
const MARKERS: &[&str] = &["java/io/Serializable", "java/lang/Cloneable"];

const THROWABLE_METHODS: &[(&str, &str)] = &[
    ("getMessage", "()Ljava/lang/String;"),
    ("getCause", "()Ljava/lang/Throwable;"),
    ("initCause", "(Ljava/lang/Throwable;)Ljava/lang/Throwable;"),
    ("printStackTrace", "()V"),
];

fn ctor_desc(shape: &str) -> &'static str {
    match shape {
        "empty" => "()V",
        "msg" => "(Ljava/lang/String;)V",
        "cause" => "(Ljava/lang/Throwable;)V",
        "msgCause" => "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        "arrayIndex" | "stringIndex" => "(I)V",
        other => unreachable!("bad ctor shape {other:?}"),
    }
}

/// Every class file of the hierarchy, with its internal name.
pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = Vec::new();
    for name in MARKERS {
        let access = ACCESS_PUBLIC | ACCESS_INTERFACE | ACCESS_ABSTRACT | 0x0020;
        out.push((*name, ClassBuilder::new().build(name, Some("java/lang/Object"), access)));
    }
    for spec in SPECS {
        let mut b = ClassBuilder::new();
        if spec.name == "java/io/InterruptedIOException" {
            b.field(ACCESS_PUBLIC, "bytesTransferred", "I");
        }
        if spec.name == THROWABLE {
            b.field(ACCESS_PRIVATE, MESSAGE_FIELD.0, MESSAGE_FIELD.1);
            b.field(ACCESS_PRIVATE, "cause", CAUSE_DESC);
            b.field(ACC_TRANSIENT, "trace", "[Ljava/lang/StackTraceElement;");
            for &(mname, mdesc) in THROWABLE_METHODS {
                b.method(ACCESS_PUBLIC | ACCESS_NATIVE, mname, mdesc);
            }
        }
        for &shape in spec.ctors {
            b.method(
                ACCESS_PUBLIC | ACCESS_NATIVE,
                "<init>",
                ctor_desc(shape),
            );
        }
        crate::delegates::declare(&mut b, spec.name);
        let mut access = ACCESS_PUBLIC | if spec.abstract_class { ACCESS_ABSTRACT } else { 0 };
        // ACC_SUPER, which javac sets on every class.
        access |= 0x0020;
        out.push((
            spec.name,
            b.build_with_interfaces(spec.name, Some(spec.super_name), access, spec.interfaces),
        ));
    }
    out
}

/// The native constructor of a shape: `empty`, `msg`, `cause`, `msgCause`, `arrayIndex` or
/// `stringIndex`. Panics on any other.
///
/// A subclass elsewhere registers it in place of a call to `super(..)`.
pub fn ctor_native(
    shape: &str,
) -> fn(&[Value], &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match shape {
        "empty" => ctor_empty,
        "msg" => ctor_msg,
        "cause" => ctor_cause,
        "msgCause" => ctor_msg_cause,
        "arrayIndex" => |a, c| ctor_index(a, c, "Array"),
        "stringIndex" => |a, c| ctor_index(a, c, "String"),
        _ => unreachable!("unknown Throwable ctor shape {shape:?}"),
    }
}

pub fn register(reg: &mut NativeRegistry) {
    for spec in SPECS {
        for &shape in spec.ctors {
            reg.register(spec.name, "<init>", ctor_desc(shape), ctor_native(shape));
        }
    }
    reg.register(THROWABLE, "getMessage", "()Ljava/lang/String;", get_message);
    reg.register(THROWABLE, "getCause", "()Ljava/lang/Throwable;", get_cause);
    reg.register(THROWABLE, "initCause", "(Ljava/lang/Throwable;)Ljava/lang/Throwable;", init_cause);
    reg.register(
        THROWABLE,
        "printStackTrace",
        "()V",
        print_stack_trace,
    );
}

/// These exceptions make their message from the index.
fn ctor_index(args: &[Value], ctx: &mut NativeCtx<'_>, what: &str) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "<init>")?;
    let index = crate::io::arg_int(args, 1, "<init>")?;
    let message = ctx.new_string(&format!("{what} index out of range: {index}"))?;
    ctor_msg(&[Value::Ref(recv), Value::Ref(message)], ctx)
}

fn inst_recv(ctx: &mut NativeCtx<'_>, args: &[Value], what: &str) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if crate::collections::is_inst(ctx, *obj) => {
            Ok(*obj)
        }
        Some(other) => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: expected a Throwable receiver, got {other:?}"),
        }),
        None => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: missing receiver"),
        }),
    }
}

fn recv_klass(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    what: &str,
) -> Result<Arc<bdj_vm::resolve::ClassEntry>, JavaFault> {
    if crate::collections::is_inst(ctx, recv) {
        ctx.runtime_class(recv)
    } else {
        Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: receiver lost its instance kind"),
        })
    }
}

fn state_slots(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    what: &str,
) -> Result<(usize, usize), JavaFault> {
    let klass = recv_klass( ctx, recv, what)?;
    let layout = ctx.instance_layout(&klass)?;
    let msg = layout
        .slot_of(MESSAGE_FIELD.0, MESSAGE_FIELD.1, THROWABLE)
        .ok_or_else(|| JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: receiver's hierarchy declares no Throwable.message"),
        })?;
    let cause = layout
        .slot_of("cause", CAUSE_DESC, THROWABLE)
        .ok_or_else(|| JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: receiver's hierarchy declares no Throwable.cause"),
        })?;
    Ok((msg, cause))
}

fn set_slot(ctx: &mut NativeCtx<'_>, recv: JRef, slot: usize, v: Value) -> Result<(), JavaFault> {
    let klass = recv_klass(ctx, recv, "Throwable state write")?;
    let layout = ctx.instance_layout(&klass)?;
    match (layout.fields.get(slot), layout.offsets.get(slot)) {
        (Some(f), Some(&off)) => ctx.machine().field_set(recv, off, &f.descriptor, v),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "Throwable state write: receiver lost its instance kind".to_string(),
        }),
    }
}

fn get_slot(ctx: &mut NativeCtx<'_>, recv: JRef, slot: usize) -> Result<Value, JavaFault> {
    let klass = recv_klass(ctx, recv, "Throwable state read")?;
    let layout = ctx.instance_layout(&klass)?;
    match (layout.fields.get(slot), layout.offsets.get(slot)) {
        (Some(f), Some(&off)) => ctx.machine().field_get(recv, off, &f.descriptor),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "Throwable state read: receiver lost its instance kind".to_string(),
        }),
    }
}

/// The throwable's own `toString()`, a String or null.
fn throwable_to_string(recv: JRef, ctx: &mut NativeCtx<'_>) -> Result<Value, JavaFault> {
    ctx.call_method(recv, "toString", "()Ljava/lang/String;", &[])
}

fn ctor_empty(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.<init>()V")?;
    let (_, cause_slot) = state_slots(ctx, recv, "Throwable.<init>()V")?;
    set_slot(ctx, recv, cause_slot,  Value::Ref(recv))?;
    Ok(None)
}

fn ctor_msg(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.<init>(String)V")?;
    let (msg_slot, cause_slot) = state_slots(ctx, recv, "Throwable.<init>(String)V")?;
    let msg = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    set_slot(ctx, recv, msg_slot,  msg)?;
    set_slot(ctx, recv, cause_slot,  Value::Ref(recv))?;
    Ok(None)
}

fn ctor_cause(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.<init>(Throwable)V")?;
    let (msg_slot, cause_slot) = state_slots(ctx, recv, "Throwable.<init>(Throwable)V")?;
    let cause = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    set_slot(ctx, recv, cause_slot,  cause.clone())?;
    let msg = match &cause {
        Value::Ref(obj) if !obj.is_null() => throwable_to_string(*obj, ctx)?,
        _ => Value::Ref(JRef::NULL),
    };
    set_slot(ctx, recv, msg_slot,  msg)?;
    Ok(None)
}

fn ctor_msg_cause(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.<init>(String;Throwable)V")?;
    let (msg_slot, cause_slot) = state_slots(ctx, recv, "Throwable.<init>(String;Throwable)V")?;
    let msg = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    let cause = args.get(2).cloned().unwrap_or(Value::Ref(JRef::NULL));
    set_slot(ctx, recv, msg_slot,  msg)?;
    // A null cause counts as set, so a later `initCause` fails, as in the JDK.
    set_slot(ctx, recv, cause_slot,  cause)?;
    Ok(None)
}

fn get_message(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.getMessage")?;
    let (msg_slot, _) = state_slots(ctx, recv, "Throwable.getMessage")?;
    Ok(Some(get_slot(ctx, recv, msg_slot)?))
}

fn get_cause(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.getCause")?;
    let (_, cause_slot) = state_slots(ctx, recv, "Throwable.getCause")?;
    let v = get_slot(ctx, recv, cause_slot)?;
    let is_sentinel = match &v {
        Value::Ref(obj) => *obj == recv,
        _ => false,
    };
    Ok(Some(if is_sentinel { Value::Ref(JRef::NULL) } else { v }))
}

fn init_cause(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.initCause")?;
    let new_cause = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    if let Value::Ref(obj) = &new_cause {
        if *obj == recv {
            return Err(JavaFault::IllegalArgumentException {
                what: "Self-causation not permitted".to_string(),
            });
        }
    }
    let (_, cause_slot) = state_slots(ctx, recv, "Throwable.initCause")?;
    let current = get_slot(ctx, recv, cause_slot)?;
    let unset = match &current {
        Value::Ref(obj) => *obj == recv,
        _ => false,
    };
    if unset {
        set_slot(ctx, recv, cause_slot,  new_cause)?;
        return Ok(Some(Value::Ref(recv)));
    }
    // The JDK writes a null cause as "a null".
    let desc = match &new_cause {
        Value::Ref(obj) if !obj.is_null() => match throwable_to_string(*obj, ctx)? {
            Value::Ref(sobj) => bdj_vm::objects::str_from_utf16(&string_units(ctx, sobj)),
            _ => String::new(),
        },
        _ => "a null".to_string(),
    };
    Err(JavaFault::IllegalStateException {
        what: format!("Can't overwrite cause with {desc}"),
    })
}

/// Prints the first line only, without stack frames.
fn print_stack_trace(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Throwable.printStackTrace")?;
    let line = throwable_to_string(recv,  ctx)?;
    if let Value::Ref(obj) = line {
        println!("{}", bdj_vm::objects::str_from_utf16(&string_units(ctx, obj)));
    }
    Ok(None)
}