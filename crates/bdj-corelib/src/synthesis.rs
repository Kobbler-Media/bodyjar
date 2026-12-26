//! Classes assembled while the machine runs: `java.lang.reflect.Proxy`'s
//! subclasses, and the calls the VM's own entry points cannot make.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, NativeRegistry, Value, VmError};

use crate::class_ref;
use crate::collections::{fget_obj, str_units};
use crate::emitter::{ClassBuilder, CodeBody, ACCESS_FINAL, ACCESS_PUBLIC, ACCESS_STATIC};
use crate::io::arg_string;
use crate::reflect::{split_descriptors, BOXES, METHOD};
use crate::string::Outcome;

const PROXY: &str = "java/lang/reflect/Proxy";
const HANDLER_INIT: &str = "(Ljava/lang/reflect/InvocationHandler;)V";
const METHODS_DESC: &str = "[Ljava/lang/reflect/Method;";
const ACC_SUPER: u16 = 0x0020;

const ACONST_NULL: u8 = 0x01;
const SIPUSH: u8 = 0x11;
const ILOAD: u8 = 0x15;
const ALOAD: u8 = 0x19;
const AALOAD: u8 = 0x32;
const AASTORE: u8 = 0x53;
const POP: u8 = 0x57;
const DUP: u8 = 0x59;
const IRETURN: u8 = 0xac;
const ARETURN: u8 = 0xb0;
const RETURN: u8 = 0xb1;
const GETSTATIC: u8 = 0xb2;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const ANEWARRAY: u8 = 0xbd;
const CHECKCAST: u8 = 0xc0;

pub fn register(reg: &mut NativeRegistry) {
    reg.register(
        PROXY,
        "define",
        format!("(Ljava/lang/String;[Ljava/lang/Class;{METHODS_DESC})Ljava/lang/Class;"),
        define_proxy,
    );
}

fn define(ctx: &mut NativeCtx<'_>, scope: ScopeId, name: &str, bytes: Vec<u8>) {
    ctx.machine().add_host_classes_in(scope, [(name, bytes)]);
}

fn with_index(code: &mut Vec<u8>, op: u8, index: u16) {
    code.push(op);
    code.extend_from_slice(&index.to_be_bytes());
}

/// The opcode for a descriptor's type, given the `int` one of its family.
fn typed(int_op: u8, desc: &str) -> u8 {
    int_op
        + match desc {
            "J" => 1,
            "F" => 2,
            "D" => 3,
            _ if desc.len() > 1 => 4,
            _ => 0,
        }
}

fn boxed_class(desc: &str) -> Option<&'static str> {
    BOXES.iter().find(|(d, _)| *d == desc).map(|(_, class)| *class)
}

/// `return (R) Proxy.call(this, methods[index], new Object[] {arguments})`
fn proxy_method(b: &mut ClassBuilder, this: &str, index: usize, name: &str, desc: &str) {
    let (params, returns) = desc[1..].split_once(')').unwrap_or_default();
    let params = split_descriptors(params);
    let methods = b.fieldref(this, "methods", METHODS_DESC);
    let mut code = vec![ALOAD, 0];
    with_index(&mut code, GETSTATIC, methods);
    with_index(&mut code, SIPUSH, index as u16);
    code.push(AALOAD);
    let mut slot = 1u8;
    if params.is_empty() {
        code.push(ACONST_NULL);
    } else {
        let object = b.class("java/lang/Object");
        with_index(&mut code, SIPUSH, params.len() as u16);
        with_index(&mut code, ANEWARRAY, object);
        for (i, param) in params.iter().enumerate() {
            code.push(DUP);
            with_index(&mut code, SIPUSH, i as u16);
            code.extend_from_slice(&[typed(ILOAD, param), slot]);
            slot = slot.saturating_add(if matches!(*param, "J" | "D") { 2 } else { 1 });
            if let Some(class) = boxed_class(param) {
                let value_of = b.methodref(class, "valueOf", &format!("({param})L{class};"));
                with_index(&mut code, INVOKESTATIC, value_of);
            }
            code.push(AASTORE);
        }
    }
    let call = b.methodref(
        PROXY,
        "call",
        "(Ljava/lang/reflect/Proxy;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;",
    );
    with_index(&mut code, INVOKESTATIC, call);
    if returns == "V" {
        code.extend_from_slice(&[POP, RETURN]);
    } else if let Some(class) = boxed_class(returns) {
        let cast = b.class(class);
        with_index(&mut code, CHECKCAST, cast);
        let value = b.methodref(class, unboxer(returns), &format!("(){returns}"));
        with_index(&mut code, INVOKEVIRTUAL, value);
        code.push(typed(IRETURN, returns));
    } else {
        let class = returns.strip_prefix('L').and_then(|r| r.strip_suffix(';')).unwrap_or(returns);
        let cast = b.class(class);
        with_index(&mut code, CHECKCAST, cast);
        code.push(ARETURN);
    }
    b.method_with_code(ACCESS_PUBLIC | ACCESS_FINAL, name, desc, CodeBody::new(code, 8, u16::from(slot)));
}

fn unboxer(desc: &str) -> &'static str {
    match desc {
        "Z" => "booleanValue",
        "B" => "byteValue",
        "C" => "charValue",
        "S" => "shortValue",
        "I" => "intValue",
        "J" => "longValue",
        "F" => "floatValue",
        _ => "doubleValue",
    }
}

fn items(ctx: &mut NativeCtx<'_>, array: Option<&Value>) -> Result<Vec<JRef>, JavaFault> {
    let Some(Value::Ref(array)) = array else {
        return Err(JavaFault::NullPointerException);
    };
    let machine = ctx.machine();
    (0..machine.arr_len_of(*array)?).map(|i| machine.ref_slot(*array, i)).collect()
}

fn define_proxy(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let name = arg_string(ctx, args, 0, "Proxy.define")?;
    let mut scope = ScopeId::ROOT;
    let mut interfaces = Vec::new();
    for class in items(ctx, args.get(1))? {
        let class = class_ref::resolve(ctx, &[Value::Ref(class)], "Proxy.define")?;
        if scope == ScopeId::ROOT {
            scope = class.scope;
        }
        interfaces.push(class.name);
    }
    let mut b = ClassBuilder::new();
    b.field(ACCESS_STATIC, "methods", METHODS_DESC);
    let init = b.methodref(PROXY, "<init>", HANDLER_INIT);
    let mut code = vec![ALOAD, 0, ALOAD, 1];
    with_index(&mut code, INVOKESPECIAL, init);
    code.push(RETURN);
    b.method_with_code(ACCESS_PUBLIC, "<init>", HANDLER_INIT, CodeBody::new(code, 2, 2));
    for (index, method) in items(ctx, args.get(2))?.into_iter().enumerate() {
        let mut text = |field: &'static str| -> Result<String, JavaFault> {
            let s = fget_obj(ctx, method, (field, "Ljava/lang/String;"), METHOD)?
                .ok_or(JavaFault::NullPointerException)?;
            Ok(String::from_utf16_lossy(&str_units(ctx, s)))
        };
        let (member, desc) = (text("name")?, text("descriptor")?);
        proxy_method(&mut b, &name, index, &member, &desc);
    }
    let implemented: Vec<&str> = interfaces.iter().map(String::as_str).collect();
    let access = ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER;
    let bytes = b.build_with_interfaces(&name, Some(PROXY), access, &implemented);
    define(ctx, scope, &name, bytes);
    let class = class_ref::load_in(ctx, scope, &name)?;
    if let Some(methods) = args.get(2) {
        class.statics.set(0, methods);
    }
    ctx.machine().class_object_pub_in(class.scope, &name).map(|c| Some(Value::Ref(c)))
}

/// Call exactly `class`'s own method, private or a constructor, on an object
/// that may be of a subclass: the VM's calls by name start at the object's class.
pub fn call_exact(
    ctx: &mut NativeCtx<'_>,
    scope: ScopeId,
    class: &str,
    name: &str,
    desc: &str,
    args: &[Value],
) -> Result<Option<Value>, VmError> {
    let (params, returns) = desc[1..].split_once(')').unwrap_or_default();
    let unique: String =
        format!("{class}${name}{desc}").chars().map(|c| if c.is_alphanumeric() { c } else { '$' }).collect();
    let helper = format!("java/lang/reflect/Call$${unique}");
    let run = format!("(L{class};{params}){returns}");
    if class_ref::load_in(ctx, scope, &helper).is_err() {
        let mut b = ClassBuilder::new();
        let target = b.methodref(class, name, desc);
        let mut code = vec![ALOAD, 0];
        let mut slot = 1u8;
        for param in split_descriptors(params) {
            code.extend_from_slice(&[typed(ILOAD, param), slot]);
            slot = slot.saturating_add(if matches!(param, "J" | "D") { 2 } else { 1 });
        }
        with_index(&mut code, INVOKESPECIAL, target);
        code.push(if returns == "V" { RETURN } else { typed(IRETURN, returns) });
        let locals = u16::from(slot);
        b.method_with_code(ACCESS_PUBLIC | ACCESS_STATIC, "run", &run, CodeBody::new(code, locals + 2, locals));
        let bytes = b.build(&helper, Some("java/lang/Object"), ACCESS_PUBLIC | ACC_SUPER);
        define(ctx, scope, &helper, bytes);
        class_ref::load_in(ctx, scope, &helper)?;
    }
    ctx.machine().invoke_static_in(scope, &helper, "run", &run, args)
}
