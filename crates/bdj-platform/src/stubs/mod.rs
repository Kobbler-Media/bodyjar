//! Classes that exist only so that discs referring to them still link. Creating one or calling a
//! method throws `UnsupportedOperationException`, but some, such as events and exceptions, can be
//! created.
//!
//! A superclass the platform does not have is declared as `java/lang/Object`, because naming a
//! missing class would break linking.

use bdj_corelib::emitter::{
    ClassBuilder, ConstVal, ExceptionRow, ACCESS_ABSTRACT, ACCESS_INTERFACE, ACCESS_NATIVE,
    ACCESS_PUBLIC, ACCESS_STATIC,
};

use crate::codegen::Body;

pub mod aacsla;
pub mod microedition;

const ACC_SUPER: u16 = 0x0020;

/// What every stub throws.
pub const UNSUPPORTED_OPERATION: &str = "java/lang/UnsupportedOperationException";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Aacsla,
    Microedition,
}

impl Family {
    /// The method of the link probe that tries this family.
    pub fn probe_method(self) -> &'static str {
        match self {
            Family::Aacsla => "probeAacsla",
            Family::Microedition => "probeMicroedition",
        }
    }
}

pub struct StubField {
    pub name: &'static str,
    pub desc: &'static str,
    /// The constant value, or `None` for a field left at its default.
    pub cval: Option<ConstVal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    /// Throws.
    Fault,
    Abstract,
    /// Is native: `crate::policy::register` checks the network policy, then throws like the others.
    Gated,
}

pub struct StubMethod {
    pub name: &'static str,
    pub desc: &'static str,
    /// Access flags besides `ACCESS_PUBLIC`; ignored for interfaces.
    pub extra: u16,
    pub behavior: Behavior,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtorBehavior {
    /// Throws.
    Fault,
    /// Calls the constructor of `Object`.
    Plain,
    /// Calls the constructor of `EventObject` with the first argument as the source.
    EventChainFirst,
    /// Calls the superclass constructor with the same arguments.
    ExceptionSuper,
}

/// How the link probe tries a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// Creates it through the constructor with this descriptor.
    Ctor(&'static str),
    /// Skips it, because it cannot be created from outside.
    None,
}

pub struct StubClass {
    pub name: &'static str,
    pub family: Family,
    pub iface: bool,
    /// Class access flags besides the usual ones.
    pub extra: u16,
    /// The superclass; `None` is `java/lang/Object`.
    pub sup: Option<&'static str>,
    pub ifaces: &'static [&'static str],
    /// The static fields.
    pub fields: &'static [StubField],
    pub methods: &'static [StubMethod],
    pub ctors: &'static [(&'static str, CtorBehavior)],
    pub touch: Touch,
}

impl StubClass {
    pub fn fault_message(&self, member: &str) -> String {
        format!("bdj stub: {}.{}", self.name, member)
    }
}

/// How many parameters a descriptor has. The VM keeps a `long` or `double` in one slot.
fn param_slots(desc: &str) -> usize {
    let inner = &desc[1..desc.find(')').expect("descriptor")];
    let mut n = 0;
    let mut i = 0;
    while i < inner.len() {
        while inner[i..].starts_with('[') {
            i += 1;
        }
        match inner.as_bytes()[i] {
            b'L' => {
                while inner.as_bytes()[i] != b';' {
                    i += 1;
                }
                i += 1;
            }
            _ => i += 1,
        }
        n += 1;
    }
    n
}

/// Pushes zeros and new objects as arguments. They are not null because `EventObject` rejects a
/// null source.
fn push_args(desc: &str, b: &mut ClassBuilder, body: &mut Body) {
    let inner = &desc[1..desc.find(')').expect("descriptor")];
    let mut i = 0;
    while i < inner.len() {
        while inner[i..].starts_with('[') {
            i += 1;
        }
        match inner.as_bytes()[i] {
            b'L' => {
                while inner.as_bytes()[i] != b';' {
                    i += 1;
                }
                i += 1;
                let obj_init = b.methodref("java/lang/Object", "<init>", "()V");
                body.op_new(b.class("java/lang/Object"))
                    .dup()
                    .invokespecial(obj_init);
            }
            b'I' | b'B' | b'Z' | b'C' | b'S' => {
                i += 1;
                body.iconst_0();
            }
            b'J' => {
                i += 1;
                body.lconst_0();
            }
            b'F' => {
                i += 1;
                body.op(0x0B); // fconst_0
            }
            b'D' => {
                i += 1;
                body.op(0x0E); // dconst_0
            }
            other => panic!(
                "probe: unsupported param byte {:?} in {desc}",
                other as char
            ),
        }
    }
}

fn fault_body(b: &mut ClassBuilder, desc: &str, msg: &str) -> bdj_corelib::emitter::CodeBody {
    let uoe_init = b.methodref(UNSUPPORTED_OPERATION, "<init>", "(Ljava/lang/String;)V");
    let msg_idx = b.string(msg);
    let mut body = Body::new();
    body.op_new(b.class(UNSUPPORTED_OPERATION));
    body.dup();
    body.ldc(msg_idx);
    body.invokespecial(uoe_init);
    body.athrow();
    body.build(3, (1 + param_slots(desc)) as u16)
}

pub fn emit(spec: &StubClass) -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let sup = spec.sup.unwrap_or("java/lang/Object");

    for f in spec.fields {
        let access = ACCESS_PUBLIC | ACCESS_STATIC;
        match &f.cval {
            Some(cval) => b.field_const(access, f.name, f.desc, cval.clone()),
            None => b.field(access, f.name, f.desc),
        }
    }

    for m in spec.methods {
        let access = if spec.iface {
            ACCESS_PUBLIC | ACCESS_ABSTRACT
        } else {
            ACCESS_PUBLIC | m.extra
        };
        if spec.iface || m.behavior == Behavior::Abstract {
            b.method(access, m.name, m.desc);
        } else if m.behavior == Behavior::Gated {
            b.method(access | ACCESS_NATIVE, m.name, m.desc);
        } else {
            let msg = spec.fault_message(&format!("{}{}", m.name, m.desc));
            let code = fault_body(&mut b, m.desc, &msg);
            b.method_with_code(access, m.name, m.desc, code);
        }
    }

    for (desc, behavior) in spec.ctors {
        let mut body = Body::new();
        match behavior {
            CtorBehavior::Fault => {
                let msg = spec.fault_message(&format!("<init>{}", desc));
                drop(body);
                let code = fault_body(&mut b, desc, &msg);
                b.method_with_code(ACCESS_PUBLIC, "<init>", desc, code);
                continue;
            }
            CtorBehavior::Plain => {
                let obj_init = b.methodref("java/lang/Object", "<init>", "()V");
                body.aload_0().invokespecial(obj_init).ret();
            }
            CtorBehavior::EventChainFirst => {
                let ev_init =
                    b.methodref("java/util/EventObject", "<init>", "(Ljava/lang/Object;)V");
                body.aload_0();
                if desc.starts_with("(L") {
                    body.aload_1(); // the source is the first reference argument
                } else {
                    body.aconst_null();
                }
                body.invokespecial(ev_init).ret();
            }
            CtorBehavior::ExceptionSuper => {
                if *desc == "()V" {
                    let init = b.methodref(sup, "<init>", "()V");
                    body.aload_0().invokespecial(init).ret();
                } else {
                    let init = b.methodref(sup, "<init>", "(Ljava/lang/String;)V");
                    body.aload_0().aload_1().invokespecial(init).ret();
                }
            }
        }
        let code = body.build(1, (1 + param_slots(desc)) as u16);
        b.method_with_code(ACCESS_PUBLIC, "<init>", desc, code);
    }

    let access = if spec.iface {
        ACCESS_PUBLIC | ACCESS_INTERFACE | ACCESS_ABSTRACT
    } else {
        ACCESS_PUBLIC | ACC_SUPER | spec.extra
    };
    let sup_for_build = if spec.iface {
        Some("java/lang/Object")
    } else {
        Some(sup)
    };
    b.build_with_interfaces(spec.name, sup_for_build, access, spec.ifaces)
}

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    specs().iter().map(|s| (s.name, emit(s))).collect()
}

pub fn specs() -> Vec<StubClass> {
    let mut out = aacsla::specs();
    out.extend(microedition::specs());
    out
}

/// A test class, `basics/LinkageProbe`, that creates every stub it can and prints `<class>|ok` or
/// `<class>|fault` for each, or `<class>|BAD` for an unexpected exception.
pub fn probe_bytes() -> Vec<u8> {
    const PROBE: &str = "basics/LinkageProbe";
    let mut b = ClassBuilder::new();

    let sys_out = b.fieldref("java/lang/System", "out", "Ljava/io/PrintStream;");
    let println = b.methodref("java/io/PrintStream", "println", "(Ljava/lang/String;)V");
    let mut p = Body::new();
    p.getstatic(sys_out).aload_0().invokevirtual(println).ret();
    let p_code = p.build(2, 1);
    b.method_with_code(
        ACCESS_PUBLIC | ACCESS_STATIC,
        "p",
        "(Ljava/lang/String;)V",
        p_code,
    );

    let throwable = b.class("java/lang/Throwable");
    let specs = specs();

    for family in [
        Family::Aacsla,
        Family::Microedition,
    ] {
        let p_idx = b.methodref(PROBE, "p", "(Ljava/lang/String;)V");
        let done_msg = b.string(match family {
            Family::Aacsla => "aacsla|done",
            Family::Microedition => "microedition|done",
        });
        let mut body = Body::new();
        let mut rows: Vec<ExceptionRow> = Vec::new();
        let mut i = 0usize;
        for spec in specs.iter().filter(|s| s.family == family) {
            let desc = match spec.touch {
                Touch::Ctor(d) => d,
                Touch::None => continue,
            };
            let ok_msg = b.string(&format!("{}|ok", spec.name));
            let fault_msg = b.string(&format!("{}|fault", spec.name));
            let ctor = b.methodref(spec.name, "<init>", desc);

            let try_start = body.pos();
            body.op_new(b.class(spec.name)).dup();
            push_args(desc, &mut b, &mut body);
            body.invokespecial(ctor).pop();
            body.goto(&format!("ok{}", i));

            body.label(&format!("hand{}", i));
            let handler_pc = body.pos();
            body.dup();
            body.op(0xc1).u16(b.class(UNSUPPORTED_OPERATION)); // instanceof
            body.ifeq(&format!("bad{}", i));
            body.pop(); // the Throwable
            body.ldc(fault_msg).invokestatic(p_idx);
            body.goto(&format!("end{}", i));
            body.label(&format!("bad{}", i));
            body.pop();
            body.ldc(b.string(&format!("{}|BAD", spec.name)))
                .invokestatic(p_idx);
            body.goto(&format!("end{}", i));

            body.label(&format!("ok{}", i));
            body.ldc(ok_msg).invokestatic(p_idx);
            body.label(&format!("end{}", i));

            rows.push(ExceptionRow {
                start_pc: try_start,
                end_pc: handler_pc,
                handler_pc,
                catch_type: throwable,
            });
            i += 1;
        }
        body.ldc(done_msg).invokestatic(p_idx).ret();
        let mut code = body.build(3, 1);
        for row in rows {
            code = code.with_exception(row.start_pc, row.end_pc, row.handler_pc, row.catch_type);
        }
        b.method_with_code(
            ACCESS_PUBLIC | ACCESS_STATIC,
            family.probe_method(),
            "()V",
            code,
        );
    }

    b.build(PROBE, Some("java/lang/Object"), ACCESS_PUBLIC | ACC_SUPER)
}
