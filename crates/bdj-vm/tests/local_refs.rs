//! References that only Rust code holds survive collections, and no longer than needed.

mod common;

use std::time::{Duration, Instant};

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, NativeCtx, Value};

const NAME: &str = "exec/Keeps";
const STRING: &str = "()Ljava/lang/String;";

fn reference(v: &Value) -> JRef {
    let Value::Ref(r) = v else { panic!("{v:?}") };
    *r
}

fn text(m: &Machine, v: &Value) -> String {
    String::from_utf16(&m.str_units_of(reference(v)).unwrap()).unwrap()
}

fn string(m: &mut Machine, s: &str) -> Value {
    let class = m.class_id("java/lang/String");
    let units: Vec<u16> = s.encode_utf16().collect();
    Value::Ref(bdj_vm::mem::objmodel::alloc_string(m.memory_mut(), class, &units).unwrap())
}

fn call_back(ctx: &mut NativeCtx<'_>, args: &[Value]) -> Result<(), JavaFault> {
    ctx.machine().call_method(reference(&args[0]), "back", "()V", &[]).map(drop).or_else(|e| match e {
        bdj_vm::VmError::Java(JavaFault::IncompatibleClassChangeError { what }) if what.ends_with("returned void") => Ok(()),
        e => Err(JavaFault::from(e)),
    })
}

fn machine(checked: bool) -> Machine {
    let mut m = common::fixture_machine();
    common::install_corelib(&mut m);
    let part = |p: &str| common::read_fixture(&format!("Keeps{p}.class"));
    m.add_host_classes([(NAME, part("")), ("exec/Keeps$Slow", part("$Slow"))]);
    m.set_checked_only(checked);
    m.set_collect_always(true);
    m.register_native(NAME, "hold", "(Lexec/Keeps;)Ljava/lang/String;", |args, ctx| {
        let made = string(ctx.machine(), "held");
        call_back(ctx, args)?;
        Ok(Some(made))
    });
    m.register_native(NAME, "take", "(Lexec/Keeps;[Ljava/lang/String;)Ljava/lang/String;", |args, ctx| {
        let array = reference(&args[1]);
        let taken = ctx.machine().ref_slot(array, 0)?;
        ctx.machine().set_ref_slot(array, 0, JRef::NULL)?;
        call_back(ctx, args)?;
        Ok(Some(Value::Ref(taken)))
    });
    m.register_native(NAME, "walk", "([Ljava/lang/Object;)I", |args, ctx| {
        let array = reference(&args[0]);
        let mut seen = 0;
        for i in 0..ctx.machine().arr_len_of(array)? {
            seen += ctx.local_frame(|c| c.machine().ref_slot(array, i).map(|r| i32::from(!r.is_null())))?;
        }
        Ok(Some(Value::Int(seen)))
    });
    m
}

fn both_tiers(test: impl Fn(Machine)) {
    [false, true].into_iter().for_each(|checked| test(machine(checked)));
}

#[test]
fn a_host_argument_survives_the_start_of_the_callees_class() {
    both_tiers(|mut m| {
        let arg = string(&mut m, "argument");
        let same = m
            .invoke_static("exec/Keeps$Slow", "same", "(Ljava/lang/String;)Ljava/lang/String;", &[arg])
            .unwrap()
            .unwrap();
        assert_eq!(text(&m, &same), "argument");
        m.invoke_static(NAME, "churn", "()I", &[]).unwrap();
        assert_eq!(text(&m, &same), "argument");
    });
}

#[test]
fn what_a_native_holds_survives_the_java_code_it_calls() {
    both_tiers(|mut m| {
        for (method, expected) in [("natives", "heldtakennull"), ("stacked", "stacked")] {
            let result = m.invoke_static(NAME, method, STRING, &[]).unwrap().unwrap();
            assert_eq!(text(&m, &result), expected);
        }
    });
}

#[test]
fn a_frame_lets_go_of_all_but_its_result() {
    both_tiers(|mut m| {
        let before = m.local_count();
        let (dropped, kept) = common::unkept(&mut m, |m| (string(m, "dropped"), string(m, "kept")));
        let kept = m.local_frame(|m| {
            string(m, "another");
            m.keep_local(reference(&kept));
            kept
        });
        assert_eq!(m.local_count(), before + 1);
        m.invoke_static(NAME, "churn", "()I", &[]).unwrap();
        assert!(m.memory().resolve(reference(&dropped)).is_err());
        assert_eq!(text(&m, &kept), "kept");
    });
}

#[test]
fn a_native_that_walks_a_million_objects_keeps_few() {
    both_tiers(|mut m| {
        let fast_enough = Duration::from_secs(if cfg!(debug_assertions) { 60 } else { 5 });
        m.set_collect_always(false);
        m.take_most_locals();
        let start = Instant::now();
        assert!(matches!(m.invoke_static(NAME, "filled", "()I", &[]), Ok(Some(Value::Int(1_000_000)))));
        assert!(start.elapsed() < fast_enough, "{:?}", start.elapsed());
        assert!(m.take_most_locals() < 16);
    });
}

#[test]
fn library_operations_on_many_objects_keep_few() {
    let mut m = machine(false);
    m.set_collect_always(false);
    let mut wrong = Vec::new();
    // The first two only move references; the rest look at each element.
    for (operation, few) in (0..=12).map(|op| (op, if op < 2 { 16 } else { 300_000 })) {
        m.take_most_locals();
        let start = Instant::now();
        let result = m.local_frame(|m| m.invoke_static(NAME, "bulk", "(I)I", &[Value::Int(operation)]));
        let (most, took) = (m.take_most_locals(), start.elapsed());
        if !matches!(result, Ok(Some(Value::Int(1..)))) || most > few || took > Duration::from_secs(120) {
            wrong.push((operation, format!("{result:?}"), most, took));
        }
    }
    assert!(wrong.is_empty(), "operation, result, references kept, time: {wrong:#?}");
}
