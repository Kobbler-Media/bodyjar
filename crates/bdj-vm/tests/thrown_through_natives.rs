//! An exception thrown by Java code a native called reaches the native's caller as the
//! object it was.

mod common;

use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, Machine, Value, VmError};

const NAME: &str = "exec/Rethrow";
const PARTS: [&str; 5] = ["", "$Mine", "$Angry", "$Nested", "$Thrower"];

fn class_file(part: &str) -> Vec<u8> {
    common::read_fixture(&format!("Rethrow{part}.class"))
}

fn both_tiers(test: impl Fn(Machine)) {
    for checked in [false, true] {
        let mut m = common::fixture_machine();
        common::install_corelib(&mut m);
        m.set_checked_only(checked);
        test(m);
    }
}

fn add_classes(m: &mut Machine) {
    m.add_host_classes_in(ScopeId::ROOT, PARTS.map(|part| (format!("{NAME}{part}"), class_file(part))));
}

fn int(m: &mut Machine, scope: ScopeId, method: &str) -> i32 {
    match m.invoke_static_in(scope, NAME, method, "()I", &[]) {
        Ok(Some(Value::Int(i))) => i,
        other => panic!("{method}: {other:?}"),
    }
}

fn collect(m: &mut Machine) {
    m.close_scope(ScopeId::ROOT);
    m.invoke_static("bench/Bench", "loop", "(II)J", &[Value::Int(20_000), Value::Int(1)]).unwrap();
}

/// Have another thread collect while this native is blocked, as in `Object.wait`.
fn collect_elsewhere(m: &mut Machine) {
    let (parts, gate) = (m.fork_parts(), m.stw_gate());
    m.publish_thread_roots();
    let block = gate.begin_block();
    std::thread::spawn(move || collect(&mut Machine::from_parts(parts))).join().unwrap();
    block.end();
}

#[test]
fn library_natives_pass_the_object_on() {
    both_tiers(|mut m| {
        add_classes(&mut m);
        let Ok(Some(Value::Ref(seen))) = m.invoke_static(NAME, "natives", "()Ljava/lang/String;", &[]) else {
            panic!("natives failed")
        };
        assert_eq!(String::from_utf16(&m.str_units_of(seen).unwrap()).unwrap(), "11111111");
    });
}

type Call = fn(&mut NativeCtx<'_>, &Value) -> Result<(), JavaFault>;

fn receiver(v: &Value) -> bdj_vm::mem::JRef {
    let Value::Ref(r) = v else { panic!("{v:?}") };
    *r
}

/// Every way a native has to call Java.
const CALLS: [(&str, Call); 4] = [
    ("NativeCtx::call_method", |ctx, target| ctx.call_method(receiver(target), "fail", "()V", &[]).map(drop)),
    ("NativeCtx::call_method_ex", |ctx, target| {
        ctx.call_method_ex(receiver(target), "fail", "()V", &[]).map(drop).map_err(JavaFault::from)
    }),
    ("Machine::call_method", |ctx, target| {
        ctx.machine().call_method(receiver(target), "fail", "()V", &[]).map(drop).map_err(JavaFault::from)
    }),
    ("Machine::invoke_static", |ctx, _| {
        ctx.machine().invoke_static("exec/Rethrow$Thrower", "failStatic", "()V", &[]).map(drop).map_err(JavaFault::from)
    }),
];

#[test]
fn every_entry_point_keeps_the_object_across_a_collection() {
    for (name, call) in CALLS {
        for collecting in [false, true] {
            both_tiers(|mut m| {
                add_classes(&mut m);
                m.register_native(NAME, "call", "(Lexec/Rethrow$Thrower;)V", move |args, ctx| {
                    let fault = call(ctx, &args[0]).unwrap_err();
                    assert_eq!(fault.java_class(), Some("exec/Rethrow$Mine"));
                    if collecting {
                        collect_elsewhere(ctx.machine());
                    }
                    Err(fault)
                });
                m.register_native(NAME, "outer", "()V", |_, ctx| {
                    ctx.machine().invoke_static(NAME, "between", "()V", &[])?;
                    Ok(None)
                });
                assert_eq!(int(&mut m, ScopeId::ROOT, "caught"), 42, "{name}");
                assert_eq!(int(&mut m, ScopeId::ROOT, "caughtNested"), 42, "{name} through two natives");
            });
        }
    }
}

#[test]
fn a_host_caller_still_sees_what_was_thrown() {
    both_tiers(|mut m| {
        add_classes(&mut m);
        m.register_native(NAME, "call", "(Lexec/Rethrow$Thrower;)V", |args, ctx| {
            ctx.call_method(receiver(&args[0]), "fail", "()V", &[]).map(Some)
        });
        match m.invoke_static(NAME, "between", "()V", &[]) {
            Err(VmError::Thrown(t)) => assert_eq!(t.class_name, "exec/Rethrow$Mine"),
            other => panic!("{other:?}"),
        }
    });
}
