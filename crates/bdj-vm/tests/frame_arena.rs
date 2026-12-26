//! Java calls keep their frames in a `Machine` arena, not on the host stack. These check deep
//! recursion, the call depth cap and the native depth count.

mod common;

use std::sync::Arc;
use std::sync::Mutex;

use bdj_vm::{JavaFault, Machine, MapClassLoader, Trap, Value, VmError};
use common::{Assembler, Method};

const PUB_STATIC: u16 = 0x0001 | 0x0008;
const PUB_NATIVE: u16 = 0x0001 | 0x0008 | 0x0100;

fn machine_with(classes: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, bytes) in classes {
        loader.insert(name, bytes);
    }
    Machine::new(Box::new(loader))
}

/// `rec(I)I`: returns 0 if n is 0, else `rec(n-1)`.
///
/// ```text
/// pc0:  iload_0
/// pc1:  ifne pc6
/// pc4:  iconst_0
/// pc5:  ireturn
/// pc6:  iload_0
/// pc7:  iconst_1
/// pc8:  isub
/// pc9:  invokestatic rec (I)I
/// pc12: ireturn
/// ```
fn rec_bytes(a: &mut Assembler, this_idx: u16) -> Vec<u8> {
    let nat = a.name_and_type("rec", "(I)I");
    let mr = a.methodref(this_idx, nat);
    vec![
        0x1a, // iload_0
        0x9a, 0x00, 0x05, // ifne pc6
        0x03, // iconst_0
        0xac, // ireturn
        0x1a, // iload_0            pc6
        0x04, // iconst_1           pc7
        0x64, // isub               pc8
        0xb8, (mr >> 8) as u8, (mr & 0xff) as u8, // invokestatic rec  pc9
        0xac, // ireturn            pc12
    ]
}

fn rec_class(a: &mut Assembler, class: &str) -> Vec<u8> {
    let this_idx = a.class(class);
    let obj_idx = a.class("java/lang/Object");
    let name = a.utf8("rec");
    let desc = a.utf8("(I)I");
    let code = rec_bytes(a, this_idx);
    let ms = vec![Method::java(PUB_STATIC, name, desc, 2, 1, code)];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

fn int_result(out: Result<Option<Value>, VmError>) -> i32 {
    match out.expect("call") {
        Some(Value::Int(i)) => i,
        other => panic!("expected int, got {other:?}"),
    }
}

/// Deep recursion uses no host stack per level, so only `max_depth` bounds it.
#[test]
fn deep_recursion_cost_no_host_stack_per_level() {
    let mut a = Assembler::new();
    let bytes = rec_class(&mut a, "arena/Rec");
    let mut m = machine_with(vec![("arena/Rec", bytes)]);
    m.set_max_call_depth(100_000);

    let deep = m.invoke_static("arena/Rec", "rec", "(I)I", &[Value::Int(3000)]);
    assert_eq!(int_result(deep), 0);

    m.set_max_call_depth(100);
    let shallow = m.invoke_static("arena/Rec", "rec", "(I)I", &[Value::Int(50)]);
    assert_eq!(int_result(shallow), 0);
    m.set_max_call_depth(16);
    let overflow = m.invoke_static("arena/Rec", "rec", "(I)I", &[Value::Int(100)]);
    assert!(
        matches!(overflow, Err(VmError::Java(JavaFault::StackOverflowError))),
        "{overflow:?}"
    );
    m.set_max_call_depth(100);
    let after = m.invoke_static("arena/Rec", "rec", "(I)I", &[Value::Int(5)]);
    assert_eq!(int_result(after), 0);
}

#[test]
fn depth_cap_still_faults_cleanly() {
    let mut a = Assembler::new();
    let bytes = rec_class(&mut a, "arena/Cap");
    let mut m = machine_with(vec![("arena/Cap", bytes)]);
    m.set_max_call_depth(16);
    let err = m
        .invoke_static("arena/Cap", "rec", "(I)I", &[Value::Int(100)])
        .expect_err("depth cap");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "{err:?}"
    );
    m.set_max_call_depth(100);
    let under = m.invoke_static("arena/Cap", "rec", "(I)I", &[Value::Int(60)]);
    assert_eq!(int_result(under), 0);
}

/// A catch-all around the recursive call catches the `StackOverflowError` in the innermost frame.
#[test]
fn soe_unwinds_to_a_handler_through_the_arena() {
    let mut a = Assembler::new();
    let this_idx = a.class("arena/Catch");
    let obj_idx = a.class("java/lang/Object");
    let nat = a.name_and_type("rec", "(I)I");
    let mr = a.methodref(this_idx, nat);
    // rec(I)I with a handler covering [6,12):
    //   pc0: iload_0; pc1: ifne pc6
    //   pc4: iconst_0; pc5: ireturn
    //   pc6..pc11: rec(n-1)
    //   pc12: ireturn
    //   pc13: iconst_0; pc14: ireturn   (handler)
    let code: Vec<u8> = [
        0x1a, // iload_0
        0x9a, 0x00, 0x05, // ifne pc6
        0x03, // iconst_0
        0xac, // ireturn
        0x1a, // iload_0            pc6   try start
        0x04, // iconst_1           pc7
        0x64, // isub               pc8
        0xb8, (mr >> 8) as u8, (mr & 0xff) as u8, // invokestatic rec  pc9
        0xac, // ireturn            pc12  try end (exclusive)
        0x03, // iconst_0           pc13  handler
        0xac, // ireturn            pc14
    ]
    .to_vec();
    let name = a.utf8("rec");
    let desc = a.utf8("(I)I");
    let ms = vec![
        Method::java(PUB_STATIC, name, desc, 2, 1, code).with_exceptions(&[(6, 12, 13, 0)])
    ];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with(vec![("arena/Catch", bytes)]);
    m.set_max_call_depth(16);
    let out = m.invoke_static("arena/Catch", "rec", "(I)I", &[Value::Int(100)]);
    assert_eq!(int_result(out), 0);
}

/// Running out of step budget mid-recursion must not leak call depth.
#[test]
fn step_budget_abort_restores_depth_bookkeeping() {
    let mut a = Assembler::new();
    let bytes = rec_class(&mut a, "arena/Budget");
    let mut m = machine_with(vec![("arena/Budget", bytes)]);
    m.set_max_call_depth(100);
    m.set_step_budget(Some(60));
    let err = m.invoke_static("arena/Budget", "rec", "(I)I", &[Value::Int(90)]);
    assert!(
        matches!(err, Err(VmError::Trap(Trap::StepBudgetExhausted))),
        "{err:?}"
    );
    m.set_step_budget(None);
    m.set_max_call_depth(20);
    let ok = m.invoke_static("arena/Budget", "rec", "(I)I", &[Value::Int(10)]);
    assert_eq!(int_result(ok), 0);
    m.set_max_call_depth(16);
    let over = m.invoke_static("arena/Budget", "rec", "(I)I", &[Value::Int(100)]);
    assert!(
        matches!(over, Err(VmError::Java(JavaFault::StackOverflowError))),
        "{over:?}"
    );
}

#[test]
fn native_depth_counts_active_native_frames() {
    let mut a = Assembler::new();
    let main_idx = a.class("pf/Main");
    let obj_idx = a.class("java/lang/Object");
    let str_idx = a.class("java/lang/String");
    let p_idx = a.class("probe/P");
    let pong_nat = a.name_and_type("pong", "()V");
    let pong_ref = a.methodref(p_idx, pong_nat);
    let go_nat = a.name_and_type("go", "()V");
    let go_ref = a.methodref(p_idx, go_nat);

    let go_name = a.utf8("go");
    let void_desc = a.utf8("()V");
    let go_code = vec![
        0xb8, (go_ref >> 8) as u8, (go_ref & 0xff) as u8, // invokestatic probe/P.go
        0xb1, // return
    ];
    let main_ms = vec![Method::java(PUB_STATIC, go_name, void_desc, 0, 0, go_code)];
    let main_bytes = a.build(main_idx, Some(obj_idx), 0x0031, &[], &main_ms);

    // `call_method` needs a callee that returns a value.
    let ping_name = a.utf8("ping");
    let ping_code = vec![
        0xb8, (pong_ref >> 8) as u8, (pong_ref & 0xff) as u8,
        0x03, // iconst_0
        0xac, // ireturn
    ];
    let ping_desc = a.utf8("()I");
    let str_ms = vec![Method::java(0x0001, ping_name, ping_desc, 1, 1, ping_code)];
    let str_bytes = a.build(str_idx, Some(obj_idx), 0x0031, &[], &str_ms);

    let go_utf8 = a.utf8("go");
    let pong_utf8 = a.utf8("pong");
    let p_bytes = a.build(
        p_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[
            Method::native(PUB_NATIVE, go_utf8, void_desc),
            Method::native(PUB_NATIVE, pong_utf8, void_desc),
        ],
    );

    let mut m = machine_with(vec![
        ("pf/Main", main_bytes),
        ("java/lang/String", str_bytes),
        ("probe/P", p_bytes),
    ]);

    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    m.register_native("probe/P", "go", "()V", move |_args, ctx| {
            sink.lock().unwrap().push(ctx.native_depth() as i32);
            let recv = ctx.new_string("x")?;
            ctx.call_method(recv, "ping", "()I", &[])?;
            sink.lock().unwrap().push(ctx.native_depth() as i32);
            Ok(None)
        });
    let sink2 = Arc::clone(&seen);
    m.register_native("probe/P", "pong", "()V", move |_args, ctx| {
            sink2.lock().unwrap().push(ctx.native_depth() as i32);
            Ok(None)
        });

    m.invoke_static("pf/Main", "go", "()V", &[]).expect("go");
    assert_eq!(*seen.lock().unwrap(), vec![1, 2, 1]);
    assert_eq!(m.native_depth(), 0);
}

/// A string held only by a native must survive the collections during a Java call it makes.
#[test]
fn native_local_ref_survives_poll_under_nested_call() {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let str_idx = a.class("java/lang/String");
    let p_idx = a.class("probe/P");
    let void_desc = a.utf8("()V");

    // A nop sled longer than `GC_POLL_INTERVAL`, so the nested call always reaches a poll.
    let burn_name = a.utf8("burn");
    let ping_name = a.utf8("ping");
    let int_desc = a.utf8("()I");
    let mut burn_code = vec![0x00; 1500]; // nop sled
    burn_code.push(0x10); // bipush
    burn_code.push(0x07); //   7
    burn_code.push(0xac); // ireturn
    let ping_code = vec![0x03, 0xac]; // iconst_0; ireturn
    let str_ms = vec![
        Method::java(0x0001, burn_name, int_desc, 1, 1, burn_code),
        Method::java(0x0001, ping_name, int_desc, 1, 1, ping_code),
    ];
    let str_bytes = a.build(str_idx, Some(obj_idx), 0x0031, &[], &str_ms);

    let go_utf8 = a.utf8("go");
    let p_bytes = a.build(
        p_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[Method::native(PUB_NATIVE, go_utf8, void_desc)],
    );

    let mut m = machine_with(vec![
        ("java/lang/String", str_bytes),
        ("probe/P", p_bytes),
    ]);

    m.register_native("probe/P", "go", "()V", |_args, ctx| {
        // Allocate about 3 MiB of garbage, past `min_gc_bytes`.
        let big = "x".repeat(512);
        for _ in 0..3000 {
            ctx.new_string(&big)?;
        }
        // Only this Rust local refers to the victim.
        let victim = ctx.new_string("victim")?;
        let recv = ctx.new_string("recv")?;
        let seven = ctx.call_method(recv, "burn", "()I", &[])?;
        assert_eq!(seven, Value::Int(7), "burn returned 7");
        let zero = ctx.call_method(victim, "ping", "()I", &[])?;
        assert_eq!(zero, Value::Int(0), "ping on the native-held ref");
        Ok(None)
    });

    m.invoke_static("probe/P", "go", "()V", &[]).expect("go");
}

/// Pushing a callee's result onto a full operand stack (1024) must trap and leave the call
/// depth exact.
#[test]
fn return_value_overflow_on_capped_caller_restores_bookkeeping() {
    let mut a = Assembler::new();
    let sink_idx = a.class("arena/Sink");
    let fill_idx = a.class("arena/Fill");
    let main_idx = a.class("arena/Capped");
    let obj_idx = a.class("java/lang/Object");
    let unit_i = a.utf8("()I");

    let z_name = a.utf8("z");
    let sink_bytes = a.build(
        sink_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[Method::java(PUB_STATIC, z_name, unit_i, 1, 0, vec![0x06, 0xac])],
    );

    let fill_name = a.utf8("fill");
    let z_nat = a.name_and_type("z", "()I");
    let z_ref = a.methodref(sink_idx, z_nat);
    let mut fill_code = vec![0x03; 1024];
    fill_code.extend_from_slice(&[0xb8, (z_ref >> 8) as u8, (z_ref & 0xff) as u8]);
    fill_code.push(0xac);
    let fill_bytes = a.build(
        fill_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[Method::java(PUB_STATIC, fill_name, unit_i, 1024, 0, fill_code)],
    );

    let main_name = a.utf8("main");
    let fill_nat = a.name_and_type("fill", "()I");
    let fill_ref = a.methodref(fill_idx, fill_nat);
    let main_code = vec![
        0xb8,
        (fill_ref >> 8) as u8,
        (fill_ref & 0xff) as u8,
        0xac,
    ];
    let main_bytes = a.build(
        main_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[Method::java(PUB_STATIC, main_name, unit_i, 2, 0, main_code)],
    );

    let rec_bytes = rec_class(&mut a, "arena/Rec");

    let mut m = machine_with(vec![
        ("arena/Sink", sink_bytes),
        ("arena/Fill", fill_bytes),
        ("arena/Capped", main_bytes),
        ("arena/Rec", rec_bytes),
    ]);

    let err = m.invoke_static("arena/Capped", "main", "()I", &[]);
    assert!(
        matches!(err, Err(VmError::Trap(Trap::OperandStackOverflow { .. }))),
        "{err:?}"
    );

    m.set_max_call_depth(2);
    let shallow = m.invoke_static("arena/Rec", "rec", "(I)I", &[Value::Int(1)]);
    assert_eq!(int_result(shallow), 0);

    m.set_max_call_depth(100);
    let err2 = m.invoke_static("arena/Capped", "main", "()I", &[]);
    assert!(
        matches!(err2, Err(VmError::Trap(Trap::OperandStackOverflow { .. }))),
        "{err2:?}"
    );
    m.set_max_call_depth(16);
    let over = m.invoke_static("arena/Rec", "rec", "(I)I", &[Value::Int(100)]);
    assert!(
        matches!(over, Err(VmError::Java(JavaFault::StackOverflowError))),
        "{over:?}"
    );
}

/// The handler covers only the invoke pc, not pc 0, so the callee's fault is caught only if it
/// is raised again at exactly that pc.
#[test]
fn cascade_reraise_attribution_is_pc_exact() {
    let mut a = Assembler::new();
    let go_idx = a.class("arena/RaisePc");
    let boom_idx = a.class("arena/Boom");
    let obj_idx = a.class("java/lang/Object");
    let void_desc = a.utf8("()V");
    let unit_i = a.utf8("()I");

    let boom_name = a.utf8("boom");
    let boom_bytes = a.build(
        boom_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[Method::java(
            PUB_STATIC,
            boom_name,
            void_desc,
            2,
            0,
            vec![0x04, 0x03, 0x6c, 0xb1],
        )],
    );

    // arena/RaisePc.go()I, with the only handler row (1, 4, 11, 0):
    //   pc0     nop
    //   pc1..3  invokestatic boom
    //   pc4..5  bipush 90   (unreachable)
    //   pc6     ireturn
    //   pc7..9  goto 11
    //   pc10    nop
    //   pc11..12 bipush 91  (handler)
    //   pc13    ireturn
    let go_name = a.utf8("go");
    let boom_nat = a.name_and_type("boom", "()V");
    let boom_ref = a.methodref(boom_idx, boom_nat);
    let go_code: Vec<u8> = vec![
        0x00, // nop                        pc0
        0xb8,
        (boom_ref >> 8) as u8,
        (boom_ref & 0xff) as u8, // invokestatic boom  pc1..3
        0x10,
        90, // bipush 90                    pc4..5
        0xac, // ireturn                    pc6
        0xa7,
        0x00,
        0x04, // goto 11                    pc7..9
        0x00, // nop filler                 pc10
        0x10,
        91, // bipush 91                    pc11..12  handler
        0xac, // ireturn                    pc13
    ];
    let go_bytes = a.build(
        go_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[
            Method::java(PUB_STATIC, go_name, unit_i, 2, 0, go_code)
                .with_exceptions(&[(1, 4, 11, 0)]),
        ],
    );

    let mut m = machine_with(vec![("arena/RaisePc", go_bytes), ("arena/Boom", boom_bytes)]);
    let out = m.invoke_static("arena/RaisePc", "go", "()I", &[]);
    assert_eq!(int_result(out), 91);
}
