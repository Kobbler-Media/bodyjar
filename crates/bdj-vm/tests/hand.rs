//! Bytecode tests on classfiles built byte by byte, for what javac never emits. Every bad case must
//! return a `VmError`, never panic.

mod common;

use bdj_vm::decoder::{decode, Cond, Ins};
use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, MapClassLoader, Trap, Value, VmError};
use common::{Assembler, Method};

const PUB_STATIC: u16 = 0x0001 | 0x0008;

fn build_class(class: &str, methods: &[(&str, &str, u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class(class);
    let obj_idx = a.class("java/lang/Object");
    let ms: Vec<Method> = methods
        .iter()
        .map(|(name, desc, max_stack, max_locals, code)| {
            let n = a.utf8(name);
            let d = a.utf8(desc);
            Method::java(PUB_STATIC, n, d, *max_stack, *max_locals, code.clone())
        })
        .collect();
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

fn machine_with(class: &str, bytes: Vec<u8>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert(class, bytes);
    Machine::new(Box::new(loader))
}

fn run(
    m: &mut Machine,
    class: &str,
    name: &str,
    desc: &str,
    args: &[Value],
) -> Result<Option<Value>, VmError> {
    m.invoke_static(class, name, desc, args)
}

fn int_result(out: Result<Option<Value>, VmError>) -> i32 {
    match out.expect("call") {
        Some(Value::Int(i)) => i,
        other => panic!("expected int, got {other:?}"),
    }
}

#[test]
fn wide_load_store_int() {
    let code: Vec<u8> = [
        0x1a,                   // iload_0
        0x59,                   // dup  (keep one copy for the add)
        0xc4, 0x36, 0x01, 0x2c, // wide istore 300
        0xc4, 0x15, 0x01, 0x2c, // wide iload 300
        0x60,                   // iadd
        0xac,                   // ireturn
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/Wide",
        build_class("hand/Wide", &[("run", "(I)I", 2, 302, code)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Wide", "run", "(I)I", &[Value::Int(211)])),
        422
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Wide", "run", "(I)I", &[Value::Int(-5)])),
        -10
    );
}

#[test]
fn wide_load_store_long() {
    let code: Vec<u8> = [
        0x09,                   // lconst_0
        0xc4, 0x37, 0x01, 0x2c, // wide lstore 300
        0xc4, 0x16, 0x01, 0x2c, // wide lload 300
        0x0a,                   // lconst_1
        0x61,                   // ladd
        0xad,                   // lreturn
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/WideL",
        build_class("hand/WideL", &[("run", "()J", 2, 302, code)]),
    );
    let out = run(&mut m, "hand/WideL", "run", "()J", &[]).expect("call");
    match out {
        Some(Value::Long(1)) => {}
        other => panic!("expected 1L, got {other:?}"),
    }
}

#[test]
fn wide_iinc() {
    let code: Vec<u8> = [
        0x10, 0x0a,                   // bipush 10
        0xc4, 0x36, 0x01, 0x2c,       // wide istore 300
        0xc4, 0x84, 0x01, 0x2c, 0xff, 0xfb, // wide iinc 300, -5
        0xc4, 0x15, 0x01, 0x2c,       // wide iload 300
        0xac,                         // ireturn
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/WideIinc",
        build_class("hand/WideIinc", &[("run", "()I", 2, 302, code)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/WideIinc", "run", "()I", &[])),
        5
    );
}

#[test]
fn wide_float_double_ref() {
    let fcode: Vec<u8> = [
        0x0c,                   // fconst_1
        0xc4, 0x38, 0x01, 0x2c, // wide fstore 300
        0xc4, 0x17, 0x01, 0x2c, // wide fload 300
        0x8b,                   // f2i
        0xac,                   // ireturn
    ]
    .to_vec();
    let dcode: Vec<u8> = [
        0x0f,                   // dconst_1
        0xc4, 0x39, 0x01, 0x2c, // wide dstore 300
        0xc4, 0x18, 0x01, 0x2c, // wide dload 300
        0x8e,                   // d2i
        0xac,                   // ireturn
    ]
    .to_vec();
    let rcode: Vec<u8> = [
        0x01,                   // aconst_null
        0xc4, 0x3a, 0x01, 0x2c, // wide astore 300
        0xc4, 0x19, 0x01, 0x2c, // wide aload 300
        0xb0,                   // areturn
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/WideF",
        build_class(
            "hand/WideF",
            &[("f", "()I", 2, 302, fcode), ("d", "()I", 2, 302, dcode)],
        ),
    );
    assert_eq!(int_result(run(&mut m, "hand/WideF", "f", "()I", &[])), 1);
    assert_eq!(int_result(run(&mut m, "hand/WideF", "d", "()I", &[])), 1);

    let mut m = machine_with(
        "hand/WideR",
        build_class("hand/WideR", &[("r", "()Ljava/lang/Object;", 2, 302, rcode)]),
    );
    let out = run(&mut m, "hand/WideR", "r", "()Ljava/lang/Object;", &[]).expect("call");
    assert!(matches!(out, Some(Value::Ref(JRef::NULL))), "{out:?}");
}

#[test]
fn wide_ret_jsr_idiom() {
    let code: Vec<u8> = [
        0x10, 0x07,       // bipush 7        pc 0..1
        0x3c,             // istore_1        pc 2
        0xa8, 0x00, 0x05, // jsr 5 (to pc 8) pc 3..5
        0x1b,             // iload_1         pc 6
        0xac,             // ireturn         pc 7
        0xc4, 0x3a, 0x01, 0x2c, // wide astore 300 pc 8..11
        0xc4, 0xa9, 0x01, 0x2c, // wide ret 300    pc 12..15
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/WideRet",
        build_class("hand/WideRet", &[("run", "(I)I", 2, 302, code)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/WideRet", "run", "(I)I", &[Value::Int(0)])),
        7
    );
}

#[test]
fn goto_w_forward() {
    let code: Vec<u8> = [
        0xc8, 0x00, 0x00, 0x00, 0x07, // goto_w 7
        0x08, // iconst_9   (skipped)
        0x07, // iconst_8   (skipped)
        0x06, // iconst_3  target
        0xac, // ireturn
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/GotoW",
        build_class("hand/GotoW", &[("run", "()I", 1, 0, code)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/GotoW", "run", "()I", &[])),
        3
    );
}

#[test]
fn goto_w_backward_loop() {
    let code: Vec<u8> = [
        0x03,                   // iconst_0      pc 0
        0x3c,                   // istore_1      pc 1
        0x10, 0x04,             // bipush 4      pc 3
        0x3d,                   // istore_2      pc 5
        0x1b,                   // iload_1       pc 6
        0x1c,                   // iload_2       pc 7
        0xa1, 0x00, 0x08,       // if_icmplt 16  pc 8
        0x1b,                   // iload_1       pc 11
        0xac,                   // ireturn       pc 12
        0x00, 0x00, 0x00,       // nops          pc 13..15
        0x1b,                   // iload_1       pc 16
        0x04,                   // iconst_1      pc 17
        0x60,                   // iadd          pc 18
        0x3c,                   // istore_1      pc 19
        0xc8, 0xff, 0xff, 0xff, 0xf2, // goto_w -14  pc 20
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/GotoWLoop",
        build_class("hand/GotoWLoop", &[("run", "()I", 2, 3, code)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/GotoWLoop", "run", "()I", &[])),
        4
    );
}

#[test]
fn tableswitch_negative_offsets_and_default() {
    let code: Vec<u8> = [
        0x1a,                   // iload_0            pc 0
        0xaa, 0x00, 0x00,       // tableswitch + pad  pc 1..3
        0x00, 0x00, 0x00, 0x37, // default = 55       pc 4   (to pc 56)
        0xff, 0xff, 0xff, 0xfe, // low = -2            pc 8
        0x00, 0x00, 0x00, 0x02, // high = 2            pc 12
        0x00, 0x00, 0x00, 0x23, // t[-2] = 35          pc 16  (to pc 36)
        0x00, 0x00, 0x00, 0x27, // t[-1] = 39          pc 20  (to pc 40)
        0x00, 0x00, 0x00, 0x2b, // t[0] = 43           pc 24  (to pc 44)
        0x00, 0x00, 0x00, 0x2f, // t[1] = 47           pc 28  (to pc 48)
        0x00, 0x00, 0x00, 0x33, // t[2] = 51           pc 32  (to pc 52)
        0x11, 0x00, 0x64,       // sipush 100          pc 36
        0xac,                   // ireturn             pc 39
        0x11, 0x00, 0xc8,       // sipush 200          pc 40
        0xac,                   // ireturn             pc 43
        0x11, 0x01, 0x2c,       // sipush 300          pc 44
        0xac,                   // ireturn             pc 47
        0x11, 0x01, 0x90,       // sipush 400          pc 48
        0xac,                   // ireturn             pc 51
        0x11, 0x01, 0xf4,       // sipush 500          pc 52
        0xac,                   // ireturn             pc 55
        0x11, 0x02, 0x58,       // sipush 600          pc 56
        0xac,                   // ireturn             pc 59
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/Switch",
        build_class("hand/Switch", &[("run", "(I)I", 1, 1, code)]),
    );
    for (key, want) in [(-2, 100), (-1, 200), (0, 300), (1, 400), (2, 500)] {
        assert_eq!(
            int_result(run(&mut m, "hand/Switch", "run", "(I)I", &[Value::Int(key)])),
            want,
            "key {key}"
        );
    }
    for key in [-3, 3, i32::MIN, i32::MAX] {
        assert_eq!(
            int_result(run(&mut m, "hand/Switch", "run", "(I)I", &[Value::Int(key)])),
            600,
            "default key {key}"
        );
    }
}

#[test]
fn lookupswitch_unsorted_keys() {
    let code: Vec<u8> = [
        0x1a,                   // iload_0            pc 0
        0xab, 0x00, 0x00,       // lookupswitch + pad pc 1..3
        0x00, 0x00, 0x00, 0x2c, // default = 44       pc 4   (to pc 45)
        0x00, 0x00, 0x00, 0x03, // npairs = 3         pc 8
        0x00, 0x00, 0x00, 0x0a, // k = 10             pc 12
        0x00, 0x00, 0x00, 0x23, // t = 35             pc 16  (to pc 36)
        0xff, 0xff, 0xff, 0xfb, // k = -5             pc 20
        0x00, 0x00, 0x00, 0x26, // t = 38             pc 24  (to pc 39)
        0x00, 0x00, 0x00, 0x00, // k = 0              pc 28
        0x00, 0x00, 0x00, 0x29, // t = 41             pc 32  (to pc 42)
        0x10, 0x0b,             // bipush 11          pc 36
        0xac,                   // ireturn            pc 38
        0x10, 0x16,             // bipush 22          pc 39
        0xac,                   // ireturn            pc 41
        0x10, 0x21,             // bipush 33          pc 42
        0xac,                   // ireturn            pc 44
        0x10, 0x2c,             // bipush 44          pc 45
        0xac,                   // ireturn            pc 47
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/Lookup",
        build_class("hand/Lookup", &[("run", "(I)I", 1, 1, code)]),
    );
    for (key, want) in [(10, 11), (-5, 22), (0, 33)] {
        assert_eq!(
            int_result(run(&mut m, "hand/Lookup", "run", "(I)I", &[Value::Int(key)])),
            want,
            "key {key}"
        );
    }
    for key in [7, -6, i32::MIN, i32::MAX] {
        assert_eq!(
            int_result(run(&mut m, "hand/Lookup", "run", "(I)I", &[Value::Int(key)])),
            44,
            "default key {key}"
        );
    }
}

#[test]
fn ifnonnull_null_and_nonnull() {
    let code: Vec<u8> = [
        0x2a,             // aload_0
        0xc7, 0x00, 0x05, // ifnonnull 6
        0x04, // iconst_1   pc 4
        0xac, // ireturn    pc 5
        0x05, // iconst_2   pc 6
        0xac, // ireturn    pc 7
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/NullPath",
        build_class("hand/NullPath", &[("run", "(Ljava/lang/Object;)I", 1, 1, code)]),
    );
    assert_eq!(
        int_result(run(
            &mut m,
            "hand/NullPath",
            "run",
            "(Ljava/lang/Object;)I",
            &[Value::Ref(JRef::NULL)]
        )),
        1
    );
    let obj = common::dummy_obj(&mut m);
    assert_eq!(
        int_result(run(
            &mut m,
            "hand/NullPath",
            "run",
            "(Ljava/lang/Object;)I",
            &[obj]
        )),
        2
    );
}

#[test]
fn java_faults_div_by_zero() {
    let idiv: Vec<u8> = [0x04, 0x03, 0x6c, 0xac].to_vec(); // 1 / 0
    let irem: Vec<u8> = [0x04, 0x03, 0x70, 0xac].to_vec(); // 1 % 0
    let mut m = machine_with(
        "hand/Div",
        build_class(
            "hand/Div",
            &[("idiv", "()I", 2, 0, idiv), ("irem", "()I", 2, 0, irem)],
        ),
    );
    for name in ["idiv", "irem"] {
        let err = run(&mut m, "hand/Div", name, "()I", &[]).expect_err("must fault");
        assert!(
            matches!(err, VmError::Java(JavaFault::ArithmeticByZero)),
            "{name}: {err:?}"
        );
    }
}

#[test]
fn java_faults_array_bounds_and_null() {
    let oob: Vec<u8> = [0x05, 0xbc, 0x0a, 0x06, 0x2e, 0xac].to_vec(); // iconst_2, newarray int, iconst_3, iaload, ireturn
    let neg: Vec<u8> = [0x02, 0xbc, 0x0a, 0x57, 0x03, 0xac].to_vec();
    let npe: Vec<u8> = [0x01, 0xbe, 0x57, 0x03, 0xac].to_vec();
    let mut m = machine_with(
        "hand/ArrayFaults",
        build_class(
            "hand/ArrayFaults",
            &[
                ("oob", "()I", 2, 0, oob),
                ("neg", "()I", 2, 0, neg),
                ("npe", "()I", 2, 0, npe),
            ],
        ),
    );
    let err = run(&mut m, "hand/ArrayFaults", "oob", "()I", &[]).expect_err("oob");
    assert!(
        matches!(
            err,
            VmError::Java(JavaFault::ArrayIndexOutOfBounds { index: 3, length: 2 })
        ),
        "{err:?}"
    );
    let err = run(&mut m, "hand/ArrayFaults", "neg", "()I", &[]).expect_err("neg");
    assert!(
        matches!(err, VmError::Java(JavaFault::NegativeArraySize { size: -1 })),
        "{err:?}"
    );
    let err = run(&mut m, "hand/ArrayFaults", "npe", "()I", &[]).expect_err("npe");
    assert!(
        matches!(err, VmError::Java(JavaFault::NullPointerException)),
        "{err:?}"
    );
}

#[test]
fn java_faults_step_budget_and_stack_overflow() {
    let loop_code: Vec<u8> = [0x84, 0x00, 0x01, 0xa7, 0xff, 0xfd].to_vec();
    let mut m = machine_with(
        "hand/Spin",
        build_class("hand/Spin", &[("run", "()I", 1, 1, loop_code)]),
    );
    m.set_step_budget(Some(1_000));
    let err = run(&mut m, "hand/Spin", "run", "()I", &[]).expect_err("budget");
    assert!(
        matches!(err, VmError::Trap(Trap::StepBudgetExhausted)),
        "{err:?}"
    );

    let mut a = Assembler::new();
    let this_idx = a.class("hand/Rec");
    let obj_idx = a.class("java/lang/Object");
    let nat = a.name_and_type("rec", "(I)I");
    let mr = a.methodref(this_idx, nat);
    let rec: Vec<u8> = [
        0x1a, // iload_0
        0x9a, 0x00, 0x05, // ifne 6
        0x03, // iconst_0    pc 4
        0xac, // ireturn     pc 5
        0x1a, // iload_0     pc 6
        0x04, // iconst_1    pc 7
        0x64, // isub        pc 8
        0xb8, (mr >> 8) as u8, (mr & 0xff) as u8, // invokestatic rec
        0xac, // ireturn
    ]
    .to_vec();
    let name_idx = a.utf8("rec");
    let desc_idx = a.utf8("(I)I");
    let ms = vec![Method::java(PUB_STATIC, name_idx, desc_idx, 2, 1, rec)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);

    let mut m = machine_with("hand/Rec", bytes.clone());
    m.set_max_call_depth(2);
    let err = run(&mut m, "hand/Rec", "rec", "(I)I", &[Value::Int(10)]).expect_err("depth");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "{err:?}"
    );
    // Small n: every VM frame costs real host stack in debug builds.
    let mut m2 = machine_with("hand/Rec", bytes);
    m2.set_max_call_depth(100);
    assert_eq!(
        int_result(run(&mut m2, "hand/Rec", "rec", "(I)I", &[Value::Int(10)])),
        0
    );
}

#[test]
fn traps_local_and_stack() {
    let oob: Vec<u8> = [0x15, 0x05, 0xac].to_vec();
    let mut m = machine_with(
        "hand/TrapLocal",
        build_class("hand/TrapLocal", &[("run", "()I", 1, 1, oob)]),
    );
    let err = run(&mut m, "hand/TrapLocal", "run", "()I", &[]).expect_err("oob");
    assert!(
        matches!(err, VmError::Trap(Trap::LocalIndexOutOfBounds { index: 5 })),
        "{err:?}"
    );

    let hole: Vec<u8> = [0x09, 0x3f, 0x1b, 0xac].to_vec(); // lconst_0, lstore_0, iload_1, ireturn
    let mut m = machine_with(
        "hand/TrapHole",
        build_class("hand/TrapHole", &[("run", "()I", 1, 2, hole)]),
    );
    let err = run(&mut m, "hand/TrapHole", "run", "()I", &[]).expect_err("hole");
    assert!(
        matches!(err, VmError::Trap(Trap::LocalSlotHole { index: 1 })),
        "{err:?}"
    );

    let under: Vec<u8> = [0x60, 0xac].to_vec();
    let mut m = machine_with(
        "hand/TrapUnder",
        build_class("hand/TrapUnder", &[("run", "()I", 1, 0, under)]),
    );
    let err = run(&mut m, "hand/TrapUnder", "run", "()I", &[]).expect_err("under");
    assert!(matches!(err, VmError::Trap(Trap::StackUnderflow { .. })), "{err:?}");

    let mismatch: Vec<u8> = [0x04, 0x01, 0x60, 0xac].to_vec(); // iconst_1, aconst_null, iadd
    let mut m = machine_with(
        "hand/TrapType",
        build_class("hand/TrapType", &[("run", "()I", 2, 0, mismatch)]),
    );
    let err = run(&mut m, "hand/TrapType", "run", "()I", &[]).expect_err("type");
    assert!(
        matches!(err, VmError::Trap(Trap::StackTypeMismatch { .. })),
        "{err:?}"
    );
}

#[test]
fn traps_pc_out_of_bounds() {
    let code: Vec<u8> = [0xa7, 0xff, 0xfe].to_vec();
    let mut m = machine_with(
        "hand/TrapPc",
        build_class("hand/TrapPc", &[("run", "()I", 1, 0, code)]),
    );
    let err = run(&mut m, "hand/TrapPc", "run", "()I", &[]).expect_err("pc");
    assert!(
        matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
        "{err:?}"
    );

    // Jumping into the middle of an instruction passes the load-time checks. pc 9 is the 0xc8 byte
    // inside the `low` field, which decodes as a goto_w with a target outside the method.
    let mid_insn: Vec<u8> = [
        0xa7, 0x00, 0x09,       // goto +9            pc 0..3
        0xaa,                   // tableswitch        pc 3
        0x00, 0x00, 0x00, 0x00, // default = 0        pc 4..8
        0x00, 0xc8, 0x00, 0x00, // low = 0x00C80000   pc 8..12
        0x00, 0xc8, 0x00, 0x00, // high = 0x00C80000  pc 12..16
        0x00, 0x00, 0x00, 0x02, // t[0] = 2           pc 16..20
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/TrapPc2",
        build_class("hand/TrapPc2", &[("run", "()I", 1, 0, mid_insn)]),
    );
    let err = run(&mut m, "hand/TrapPc2", "run", "()I", &[]).expect_err("pc2");
    assert!(
        matches!(err, VmError::Trap(Trap::PcOutOfBounds { .. })),
        "{err:?}"
    );
}

#[test]
fn verify_rejects_bad_code_at_load() {
    let indy: Vec<u8> = [0x03, 0xba, 0x00, 0x01, 0x57, 0x03, 0xac].to_vec();
    let mut m = machine_with(
        "hand/Indy",
        build_class("hand/Indy", &[("run", "()I", 2, 0, indy)]),
    );
    let err = run(&mut m, "hand/Indy", "run", "()I", &[]).expect_err("indy");
    assert!(
        matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
        "{err:?}"
    );

    let bad_op: Vec<u8> = [0x03, 0xd0, 0x57, 0x03, 0xac].to_vec();
    let mut m = machine_with(
        "hand/BadOp",
        build_class("hand/BadOp", &[("run", "()I", 2, 0, bad_op)]),
    );
    let err = run(&mut m, "hand/BadOp", "run", "()I", &[]).expect_err("opcode");
    assert!(
        matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
        "{err:?}"
    );

    let bad_ldc: Vec<u8> = [0x03, 0x12, 0x7f, 0xff, 0x57, 0x03, 0xac].to_vec();
    let mut m = machine_with(
        "hand/BadLdc",
        build_class("hand/BadLdc", &[("run", "()I", 2, 0, bad_ldc)]),
    );
    let err = run(&mut m, "hand/BadLdc", "run", "()I", &[]).expect_err("ldc");
    assert!(
        matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
        "{err:?}"
    );

    let far_branch: Vec<u8> = [0xa7, 0x7f, 0xff].to_vec();
    let mut m = machine_with(
        "hand/FarBranch",
        build_class("hand/FarBranch", &[("run", "()I", 1, 0, far_branch)]),
    );
    let err = run(&mut m, "hand/FarBranch", "run", "()I", &[]).expect_err("branch");
    assert!(
        matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
        "{err:?}"
    );
}

#[test]
fn decoder_unit_traps() {
    let (ins, next) = decode(&[0x84, 0x03, 0xff], 0, 52).expect("decode");
    assert!(matches!(ins, Ins::Iinc { idx: 3, inc: -1 }), "{ins:?}");
    assert_eq!(next, 3);

    let (ins, _) = decode(&[0xc4, 0x84, 0x01, 0x2c, 0xff, 0xfb], 0, 52).expect("decode");
    assert!(matches!(ins, Ins::Iinc { idx: 300, inc: -5 }), "{ins:?}");

    let (ins, _) = decode(&[0x9c, 0x00, 0x00], 0, 52).expect("decode");
    assert!(matches!(ins, Ins::If { cond: Cond::Ge, .. }), "{ins:?}");
    let (ins, _) = decode(&[0x9e, 0x00, 0x00], 0, 52).expect("decode");
    assert!(matches!(ins, Ins::If { cond: Cond::Le, .. }), "{ins:?}");

    assert!(matches!(
        decode(&[0xd0], 0, 52),
        Err(Trap::InvalidOpcode { opcode: 0xd0, .. })
    ));

    assert!(matches!(
        decode(&[0x10], 0, 52),
        Err(Trap::TruncatedInstruction { opcode: 0x10, .. })
    ));

    let bad_table: Vec<u8> = [
        0xaa, 0x00, 0x00, // tableswitch + pad
        0x00, 0x00, 0x00, 0x00, // default
        0xff, 0xff, 0xff, 0xfb, // low = -5
        0x00, 0x00, 0x00, 0x01, // high = 1
        0x00,
    ]
    .to_vec();
    assert!(matches!(
        decode(&bad_table, 0, 52),
        Err(Trap::BadSwitchTable { .. })
    ));

    // Switch operands start at the next 4-byte boundary (JVMS 6.5 tableswitch).
    let padded: Vec<u8> = [
        0x1a,                   // iload_0
        0xaa, 0x00, 0x00,       // tableswitch at pc 1, pad to 4
        0x00, 0x00, 0x00, 0x05, // default
        0x00, 0x00, 0x00, 0x00, // low = 0
        0x00, 0x00, 0x00, 0x00, // high = 0
        0x00, 0x00, 0x00, 0x02, // t[0]
    ]
    .to_vec();
    let (_, next) = decode(&padded, 1, 52).expect("decode padded");
    assert_eq!(next, 20);
}

#[test]
fn ldc2_w_long() {
    let mut a = Assembler::new();
    let this_idx = a.class("hand/Ldc2");
    let obj_idx = a.class("java/lang/Object");
    let li = a.long(0x1234_5678_9abc_def0u64 as i64);
    let code: Vec<u8> = [
        0x14, (li >> 8) as u8, (li & 0xff) as u8, // ldc2_w
        0x09, // lconst_0
        0x61, // ladd
        0xad, // lreturn
    ]
    .to_vec();
    let name_idx = a.utf8("run");
    let desc_idx = a.utf8("()J");
    let ms = vec![Method::java(PUB_STATIC, name_idx, desc_idx, 2, 0, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/Ldc2", bytes);
    const WANT: i64 = 0x1234_5678_9abc_def0u64 as i64;
    let out = run(&mut m, "hand/Ldc2", "run", "()J", &[]).expect("call");
    match out {
        Some(Value::Long(WANT)) => {}
        other => panic!("expected the long constant, got {other:?}"),
    }
}

#[test]
fn invokestatic_java_to_java() {
    let mut a = Assembler::new();
    let this_idx = a.class("hand/Call");
    let obj_idx = a.class("java/lang/Object");
    let nat = a.name_and_type("add", "(II)I");
    let mr = a.methodref(this_idx, nat);
    let add_code: Vec<u8> = [0x1a, 0x1b, 0x60, 0xac].to_vec(); // iload_0, iload_1, iadd, ireturn
    let run_code: Vec<u8> = [
        0x06, // iconst_3
        0x07, // iconst_4
        0xb8, (mr >> 8) as u8, (mr & 0xff) as u8, // invokestatic add
        0xac, // ireturn
    ]
    .to_vec();
    let add_name = a.utf8("add");
    let add_desc = a.utf8("(II)I");
    let run_name = a.utf8("run");
    let run_desc = a.utf8("()I");
    let ms = vec![
        Method::java(PUB_STATIC, add_name, add_desc, 2, 2, add_code),
        Method::java(PUB_STATIC, run_name, run_desc, 1, 0, run_code),
    ];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/Call", bytes);
    assert_eq!(
        int_result(run(&mut m, "hand/Call", "run", "()I", &[])),
        7
    );
}

#[test]
fn fcmp_dcmp_nan_results() {
    let f_l: Vec<u8> = [0x0b, 0x0b, 0x6e, 0x0c, 0x95, 0xac].to_vec(); // 0/0, 1, fcmpl
    let f_g: Vec<u8> = [0x0b, 0x0b, 0x6e, 0x0c, 0x96, 0xac].to_vec(); // fcmpg
    let d_l: Vec<u8> = [0x0e, 0x0e, 0x6f, 0x0f, 0x97, 0xac].to_vec(); // dcmpl
    let d_g: Vec<u8> = [0x0e, 0x0e, 0x6f, 0x0f, 0x98, 0xac].to_vec(); // dcmpg
    let mut m = machine_with(
        "hand/FcmpNan",
        build_class(
            "hand/FcmpNan",
            &[
                ("fl", "()I", 2, 0, f_l),
                ("fg", "()I", 2, 0, f_g),
                ("dl", "()I", 2, 0, d_l),
                ("dg", "()I", 2, 0, d_g),
            ],
        ),
    );
    assert_eq!(int_result(run(&mut m, "hand/FcmpNan", "fl", "()I", &[])), -1, "fcmpl NaN");
    assert_eq!(int_result(run(&mut m, "hand/FcmpNan", "fg", "()I", &[])), 1, "fcmpg NaN");
    assert_eq!(int_result(run(&mut m, "hand/FcmpNan", "dl", "()I", &[])), -1, "dcmpl NaN");
    assert_eq!(int_result(run(&mut m, "hand/FcmpNan", "dg", "()I", &[])), 1, "dcmpg NaN");

    let lt: Vec<u8> = [0x0c, 0x0d, 0x95, 0xac].to_vec(); // fconst_1, fconst_2, fcmpl
    let gt: Vec<u8> = [0x0d, 0x0c, 0x95, 0xac].to_vec();
    let eq: Vec<u8> = [0x0c, 0x0c, 0x96, 0xac].to_vec();
    let mut m = machine_with(
        "hand/FcmpOk",
        build_class(
            "hand/FcmpOk",
            &[
                ("lt", "()I", 2, 0, lt),
                ("gt", "()I", 2, 0, gt),
                ("eq", "()I", 2, 0, eq),
            ],
        ),
    );
    assert_eq!(int_result(run(&mut m, "hand/FcmpOk", "lt", "()I", &[])), -1);
    assert_eq!(int_result(run(&mut m, "hand/FcmpOk", "gt", "()I", &[])), 1);
    assert_eq!(int_result(run(&mut m, "hand/FcmpOk", "eq", "()I", &[])), 0);
}

fn w_istore(i: u16) -> Vec<u8> { vec![0xc4, 0x36, (i >> 8) as u8, (i & 0xff) as u8] }
fn w_lstore(i: u16) -> Vec<u8> { vec![0xc4, 0x37, (i >> 8) as u8, (i & 0xff) as u8] }
fn w_dstore(i: u16) -> Vec<u8> { vec![0xc4, 0x39, (i >> 8) as u8, (i & 0xff) as u8] }
fn w_iload(i: u16) -> Vec<u8> { vec![0xc4, 0x15, (i >> 8) as u8, (i & 0xff) as u8] }
fn w_lload(i: u16) -> Vec<u8> { vec![0xc4, 0x16, (i >> 8) as u8, (i & 0xff) as u8] }

fn horner(slots: &[u16]) -> Vec<u8> {
    let mut v = w_iload(slots[0]);
    for &s in &slots[1..] {
        v.extend_from_slice(&[0x11, 0x00, 0x0a, 0x68]); // sipush 10; imul
        v.extend_from_slice(&w_iload(s));
        v.push(0x60); // iadd
    }
    v
}

/// JVMS 6.5 dup_x2: value1 is always category 1, and the form depends on the category of value2.
#[test]
fn dup_x2_form2_category2() {
    let corrupt: Vec<u8> = [
        0x11, 0x00, 0x09, // sipush 9   (sentinel below)
        0x0f,             // dconst_1   (value2, category 2)
        0x10, 0x07,       // bipush 7   (value1, category 1)
        0x5b,             // dup_x2
        0x57,             // pop   (drops the duplicate of value1)
        0x8e,             // d2i   (1.0d to 1)
        0x57,             // pop   (drops the 1)
        0x5f,             // swap
        0xac,             // ireturn (returns 9)
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/DupX2F2",
        build_class("hand/DupX2F2", &[("run", "()I", 3, 0, corrupt)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/DupX2F2", "run", "()I", &[])),
        9,
        "dup_x2 form 2 corrupted the stack (old code returned 7)"
    );

    let bare: Vec<u8> = [
        0x0f,             // dconst_1
        0x10, 0x07,       // bipush 7
        0x5b,             // dup_x2 to [7, 1.0d, 7]
        0x57,             // pop
        0x8e,             // d2i
        0x57,             // pop
        0xac,             // ireturn (returns 7)
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/DupX2F2b",
        build_class("hand/DupX2F2b", &[("run", "()I", 3, 0, bare)]),
    );
    assert_eq!(int_result(run(&mut m, "hand/DupX2F2b", "run", "()I", &[])), 7);

    let mut f1: Vec<u8> = vec![0x11, 0x00, 0x09, 0x10, 0x05, 0x10, 0x07, 0x5b];
    for s in 0..4u16 {
        f1.extend_from_slice(&w_istore(s));
    }
    f1.extend_from_slice(&horner(&[0, 1, 2, 3]));
    f1.push(0xac);
    let mut m = machine_with(
        "hand/DupX2F1",
        build_class("hand/DupX2F1", &[("run", "()I", 4, 4, f1)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/DupX2F1", "run", "()I", &[])),
        7597,
        "dup_x2 form 1 shape changed"
    );
}

/// JVMS 6.5 dup2_x2 has four forms, picked by the categories of the top values.
#[test]
fn dup2_x2_form2_category2() {
    let mut f3: Vec<u8> = vec![0x11, 0x00, 0x03, 0x0f, 0x10, 0x05, 0x10, 0x07, 0x5e];
    f3.extend_from_slice(&w_istore(0));
    f3.extend_from_slice(&w_istore(1));
    f3.extend_from_slice(&w_dstore(2));
    f3.extend_from_slice(&w_istore(3));
    f3.extend_from_slice(&w_istore(4));
    f3.extend_from_slice(&w_istore(5));
    f3.extend_from_slice(&horner(&[0, 1, 3, 4, 5]));
    f3.push(0xac);
    let mut m = machine_with(
        "hand/Dup2X2F3",
        build_class("hand/Dup2X2F3", &[("run", "()I", 6, 6, f3)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Dup2X2F3", "run", "()I", &[])),
        75753,
        "dup2_x2 form 3 corrupted the stack"
    );

    let bare: Vec<u8> = [
        0x0f,             // dconst_1  (v3, category 2)
        0x10, 0x05,       // bipush 5  (v2)
        0x10, 0x07,       // bipush 7  (v1)
        0x5e,             // dup2_x2 to [5, 7, 1.0d, 5, 7]
        0x57,             // pop
        0x57,             // pop
        0x8e,             // d2i
        0x60,             // iadd
        0x57,             // pop
        0xac,             // ireturn (returns 5)
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/Dup2X2F3b",
        build_class("hand/Dup2X2F3b", &[("run", "()I", 5, 0, bare)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Dup2X2F3b", "run", "()I", &[])),
        5,
        "dup2_x2 form 3 underflow discriminator"
    );

    let mut f2: Vec<u8> = vec![0x11, 0x00, 0x07, 0x10, 0x03, 0x10, 0x05, 0x11, 0x00, 0x0b, 0x85, 0x5e];
    f2.extend_from_slice(&w_lstore(0));
    f2.extend_from_slice(&w_istore(1));
    f2.extend_from_slice(&w_istore(2));
    f2.extend_from_slice(&w_lstore(3));
    f2.extend_from_slice(&w_istore(5));
    f2.extend_from_slice(&horner(&[1, 2, 5]));
    f2.push(0xac);
    let mut m = machine_with(
        "hand/Dup2X2F2",
        build_class("hand/Dup2X2F2", &[("run", "()I", 6, 6, f2)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Dup2X2F2", "run", "()I", &[])),
        537,
        "dup2_x2 form 2 corrupted the stack"
    );

    let mut f4: Vec<u8> = vec![0x11, 0x00, 0x07, 0x11, 0x00, 0x0d, 0x85, 0x11, 0x00, 0x0b, 0x85, 0x5e];
    f4.extend_from_slice(&w_lstore(0));
    f4.extend_from_slice(&w_lstore(2));
    f4.extend_from_slice(&w_lstore(4));
    f4.extend_from_slice(&w_istore(6));
    f4.extend_from_slice(&w_lload(0));
    f4.push(0x88); // l2i
    f4.extend_from_slice(&[0x11, 0x00, 0x0a, 0x68]); // sipush 10; imul
    f4.extend_from_slice(&w_lload(2));
    f4.push(0x88); // l2i
    f4.push(0x60); // iadd
    f4.extend_from_slice(&[0x11, 0x03, 0xe8, 0x68]); // sipush 1000; imul
    f4.extend_from_slice(&w_iload(6));
    f4.push(0x60); // iadd
    f4.push(0xac);
    let mut m = machine_with(
        "hand/Dup2X2F4",
        build_class("hand/Dup2X2F4", &[("run", "()I", 6, 7, f4)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Dup2X2F4", "run", "()I", &[])),
        123007,
        "dup2_x2 form 4 corrupted the stack"
    );

    let mut f1: Vec<u8> = vec![0x11, 0x00, 0x07, 0x10, 0x03, 0x10, 0x05, 0x10, 0x0b, 0x5e];
    for s in 0..6u16 {
        f1.extend_from_slice(&w_istore(s));
    }
    f1.extend_from_slice(&horner(&[0, 1, 2, 3, 4, 5]));
    f1.push(0xac);
    let mut m = machine_with(
        "hand/Dup2X2F1",
        build_class("hand/Dup2X2F1", &[("run", "()I", 6, 6, f1)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Dup2X2F1", "run", "()I", &[])),
        1153815,
        "dup2_x2 form 1 shape changed"
    );
}

#[test]
fn dup2_x1_forms() {
    let mut f1: Vec<u8> = vec![0x10, 0x07, 0x10, 0x03, 0x10, 0x05, 0x5d];
    for s in 0..5u16 {
        f1.extend_from_slice(&w_istore(s));
    }
    f1.extend_from_slice(&horner(&[0, 1, 2, 3, 4]));
    f1.push(0xac);
    let mut m = machine_with(
        "hand/Dup2X1F1",
        build_class("hand/Dup2X1F1", &[("run", "()I", 5, 5, f1)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Dup2X1F1", "run", "()I", &[])),
        53753,
        "dup2_x1 form 1 corrupted the stack"
    );

    let mut f2: Vec<u8> = vec![0x10, 0x07, 0x10, 0x03, 0x11, 0x00, 0x0b, 0x85, 0x5d];
    f2.extend_from_slice(&w_lstore(0));
    f2.extend_from_slice(&w_istore(1));
    f2.extend_from_slice(&w_lstore(2));
    f2.extend_from_slice(&w_istore(3));
    f2.extend_from_slice(&horner(&[1, 3]));
    f2.push(0xac);
    let mut m = machine_with(
        "hand/Dup2X1F2",
        build_class("hand/Dup2X1F2", &[("run", "()I", 4, 4, f2)]),
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Dup2X1F2", "run", "()I", &[])),
        37,
        "dup2_x1 form 2 corrupted the stack"
    );
}

#[test]
fn switch_tables_validated_at_load() {
    let ts: Vec<u8> = [
        0x1a,                   // iload_0            pc 0
        0xaa, 0x00, 0x00,       // tableswitch + pad  pc 1..3
        0x00, 0x00, 0x27, 0x10, // default = 10000    pc 4..8
        0x00, 0x00, 0x00, 0x00, // low = 0            pc 8..12
        0x00, 0x00, 0x00, 0x00, // high = 0           pc 12..16
        0x00, 0x00, 0x00, 0x02, // t[0] = 2 (valid)   pc 16..20
        0xac,                   // ireturn            pc 20
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/BadSwitch",
        build_class("hand/BadSwitch", &[("run", "(I)I", 1, 1, ts)]),
    );
    let err = run(&mut m, "hand/BadSwitch", "run", "(I)I", &[Value::Int(0)]).expect_err("ts");
    assert!(
        matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
        "tableswitch default out of range must fail at load: {err:?}"
    );

    let ls: Vec<u8> = [
        0x1a,                   // iload_0            pc 0
        0xab, 0x00,             // lookupswitch + pad pc 1..2
        0x00, 0x00, 0x00, 0x02, // default = 2 (valid) pc 4..8
        0x00, 0x00, 0x00, 0x01, // npairs = 1         pc 8..12
        0x00, 0x00, 0x27, 0x10, // key 10000          pc 12..16
        0x00, 0x00, 0x27, 0x10, // target = 10000     pc 16..20
        0xac,                   // ireturn            pc 20
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/BadLookup",
        build_class("hand/BadLookup", &[("run", "(I)I", 1, 1, ls)]),
    );
    let err = run(&mut m, "hand/BadLookup", "run", "(I)I", &[Value::Int(0)]).expect_err("ls");
    assert!(
        matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
        "lookupswitch pair target out of range must fail at load: {err:?}"
    );
}

/// goto_w and jsr_w are accepted at every class version from 45, as a JDK does.
#[test]
fn goto_w_jsr_w_accepted_at_all_majors() {
    let gw: Vec<u8> = [0xc8, 0x00, 0x00, 0x00, 0x02, 0x03, 0xac].to_vec();
    let jw: Vec<u8> = [0xc9, 0x00, 0x00, 0x00, 0x00, 0xac].to_vec();
    for major in [45u16, 46, 47, 48, 49, 50, 51, 52] {
        assert!(
            matches!(decode(&gw, 0, major), Ok((Ins::GotoW(2), _))),
            "goto_w must decode at major {major} (HotSpot accepts it there)"
        );
        assert!(
            matches!(decode(&jw, 0, major), Ok((Ins::JsrW(0), _))),
            "jsr_w must decode at major {major} (HotSpot accepts it there)"
        );
    }

    let code: Vec<u8> = [
        0xc8, 0x00, 0x00, 0x00, 0x02, // goto_w +2 to pc 7
        0x10, 0x01,                   // bipush 1 (skipped)
        0x10, 0x02,                   // bipush 2
        0xac,                         // ireturn (returns 2)
    ]
    .to_vec();
    let mut a = Assembler::new();
    let this_idx = a.class("hand/GotoW48");
    let obj_idx = a.class("java/lang/Object");
    let name_idx = a.utf8("run");
    let desc_idx = a.utf8("()I");
    let ms = vec![Method::java(PUB_STATIC, name_idx, desc_idx, 1, 0, code)];
    let bytes = a.build_opts(this_idx, Some(obj_idx), 0x0031, &[], &ms, &[], 48);
    let mut m = machine_with("hand/GotoW48", bytes);
    assert_eq!(
        int_result(run(&mut m, "hand/GotoW48", "run", "()I", &[])),
        2
    );
}

#[test]
fn invoke_underflow_names_invoke_pc() {
    let mut a = Assembler::new();
    let this_idx = a.class("hand/Underflow");
    let obj_idx = a.class("java/lang/Object");
    let target = a.class("hand/Elsewhere");
    let nat = a.name_and_type("add", "(I)I");
    let mr = a.methodref(target, nat);
    let run_name = a.utf8("run");
    let run_desc = a.utf8("()I");
    let code: Vec<u8> = vec![0xb8, (mr >> 8) as u8, (mr & 0xff) as u8, 0xac];
    let ms = vec![Method::java(PUB_STATIC, run_name, run_desc, 1, 0, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/Underflow", bytes);
    let err = run(&mut m, "hand/Underflow", "run", "()I", &[]).expect_err("empty stack");
    assert!(
        matches!(
            err,
            VmError::Trap(Trap::StackUnderflow { pc: 0 }) // pc 0 = the invoke, not the advanced pc
        ),
        "underflow must name the invoke's pc: {err:?}"
    );
}


/// The locals reserved up front are capped, so `max_locals = 65535` cannot force a huge allocation
/// per frame.
#[test]
fn locals_reservation_is_capped() {
    let ok: Vec<u8> = [
        0x10, 0x07,       // bipush 7
        0xc4, 0x36, 0x01, 0xf4, // wide istore 500
        0xc4, 0x15, 0x01, 0xf4, // wide iload 500
        0xac,             // ireturn (returns 7)
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/ResIn",
        build_class("hand/ResIn", &[("run", "()I", 2, 65535, ok)]),
    );
    assert_eq!(int_result(run(&mut m, "hand/ResIn", "run", "()I", &[])), 7);

    let far: Vec<u8> = [
        0xc4, 0x15, 0x07, 0xd0, // wide iload 2000 (> 1024)
        0xac,                   // ireturn
    ]
    .to_vec();
    let mut m = machine_with(
        "hand/ResFar",
        build_class("hand/ResFar", &[("run", "()I", 2, 65535, far)]),
    );
    let err = run(&mut m, "hand/ResFar", "run", "()I", &[]).expect_err("far local");
    assert!(
        matches!(err, VmError::Trap(Trap::LocalIndexOutOfBounds { .. })),
        "{err:?}"
    );

    let mut a = Assembler::new();
    let this_idx = a.class("hand/ResRec");
    let obj_idx = a.class("java/lang/Object");
    let nat = a.name_and_type("rec", "()V");
    let mr = a.methodref(this_idx, nat);
    let rec: Vec<u8> = [
        0xb8, (mr >> 8) as u8, (mr & 0xff) as u8, // invokestatic rec
        0xb1, // return
    ]
    .to_vec();
    let name_idx = a.utf8("rec");
    let desc_idx = a.utf8("()V");
    let ms = vec![Method::java(PUB_STATIC, name_idx, desc_idx, 0, 65535, rec)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/ResRec", bytes);
    m.set_max_call_depth(16);
    let err = run(&mut m, "hand/ResRec", "rec", "()V", &[]).expect_err("depth");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "{err:?}"
    );
}

#[test]
fn instance_field_defaults_are_jvm_values() {
    let mut a = Assembler::new();
    let this_idx = a.class("hand/Defs");
    let obj_idx = a.class("java/lang/Object");
    let mk = |a: &mut Assembler, name: &str, desc: &str| common::Field {
        access: 0x0001,
        name_idx: a.utf8(name),
        desc_idx: a.utf8(desc),
    };
    let fields = vec![
        mk(&mut a, "i", "I"),
        mk(&mut a, "l", "J"),
        mk(&mut a, "d", "D"),
        mk(&mut a, "f", "F"),
        mk(&mut a, "r", "Lhand/Defs;"),
        mk(&mut a, "arr", "[I"),
    ];
    let n_init = a.name_and_type("<init>", "()V");
    let mr_init = a.methodref(this_idx, n_init);
    let refs: Vec<(u16, &str, &str)> = [
        ("i", "I"),
        ("l", "J"),
        ("d", "D"),
        ("f", "F"),
        ("r", "Lhand/Defs;"),
        ("arr", "[I"),
    ]
    .iter()
    .map(|&(name, desc)| {
        let n = a.name_and_type(name, desc);
        (a.fieldref(this_idx, n), name, desc)
    })
    .collect();

    const FAIL: u16 = 59;
    let rel = |pc: u16| FAIL - pc;
    let (fr_i, _, _) = refs[0];
    let (fr_l, _, _) = refs[1];
    let (fr_d, _, _) = refs[2];
    let (fr_f, _, _) = refs[3];
    let (fr_r, _, _) = refs[4];
    let (fr_arr, _, _) = refs[5];
    let u2 = |i: u16| vec![(i >> 8) as u8, (i & 0xff) as u8];
    let mut code = vec![0xbb];
    code.extend_from_slice(&u2(this_idx)[..]);
    code.push(0x59); // dup
    code.push(0xb7); // invokespecial
    code.extend_from_slice(&u2(mr_init)[..]);
    code.push(0x59);
    code.push(0xb4);
    code.extend_from_slice(&u2(fr_i)[..]);
    code.push(0x03); // iconst_0
    code.push(0xa0); // if_icmpne
    code.extend_from_slice(&u2(rel(12))[..]);
    code.push(0x59);
    code.push(0xb4);
    code.extend_from_slice(&u2(fr_l)[..]);
    code.push(0x09); // lconst_0
    code.push(0x94); // lcmp
    code.push(0x9a); // ifne
    code.extend_from_slice(&u2(rel(21))[..]);
    code.push(0x59);
    code.push(0xb4);
    code.extend_from_slice(&u2(fr_d)[..]);
    code.push(0x0e); // dconst_0
    code.push(0x98); // dcmpg
    code.push(0x9a); // ifne
    code.extend_from_slice(&u2(rel(30))[..]);
    code.push(0x59);
    code.push(0xb4);
    code.extend_from_slice(&u2(fr_f)[..]);
    code.push(0x0b); // fconst_0
    code.push(0x96); // fcmpg
    code.push(0x9a); // ifne
    code.extend_from_slice(&u2(rel(39))[..]);
    code.push(0x59);
    code.push(0xb4);
    code.extend_from_slice(&u2(fr_r)[..]);
    code.push(0xc7); // ifnonnull
    code.extend_from_slice(&u2(rel(46))[..]);
    code.push(0x59);
    code.push(0xb4);
    code.extend_from_slice(&u2(fr_arr)[..]);
    code.push(0xc7); // ifnonnull
    code.extend_from_slice(&u2(rel(53))[..]);
    code.push(0x57); // pop (the object)
    code.push(0x04); // iconst_1
    code.push(0xac); // ireturn
    code.push(0x03);
    code.push(0xac);
    assert_eq!(code.len(), FAIL as usize + 2, "offset layout drift");

    let init = Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), 1, 1, vec![0xb1]);
    let defaults = Method::java(
        PUB_STATIC,
        a.utf8("defaults"),
        a.utf8("()Z"),
        3,
        1,
        code,
    );
    let bytes = a.build(this_idx, Some(obj_idx), 0x0021, &fields, &[init, defaults]);
    let mut m = machine_with("hand/Defs", bytes);
    assert_eq!(
        int_result(run(&mut m, "hand/Defs", "defaults", "()Z", &[])),
        1,
        "fresh instances must read JVM default field values"
    );

}

/// A private method never enters the vtable, so invokevirtual on `PrivP.m` must not select
/// `PrivQ`'s private `m` (JVMS 5.4.6). javac cannot emit this.
#[test]
fn private_method_never_participates_in_dispatch() {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let p_idx = a.class("hand/PrivP");
    let q_idx = a.class("hand/PrivQ");
    let drv_idx = a.class("hand/PrivDrv");
    let m_name = a.utf8("m");
    let m_desc = a.utf8("()I");

    let obj_nat = a.name_and_type("<init>", "()V");
    let obj_init = a.methodref(obj_idx, obj_nat);
    let p_m = Method::java(0x0001, m_name, m_desc, 1, 1, vec![0x04, 0xac]);
    let p_init = Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), 1, 1, {
        let mut c = vec![0x2a, 0xb7];
        c.extend_from_slice(&be2(obj_init));
        c.push(0xb1);
        c
    });
    let bytes_p = a.build(p_idx, Some(obj_idx), 0x0021, &[], &[p_m, p_init]);

    let p_init_nat = a.name_and_type("<init>", "()V");
    let p_init_m = a.methodref(p_idx, p_init_nat);
    let q_m = Method::java(0x0002, a.utf8("m"), a.utf8("()I"), 1, 1, vec![0x05, 0xac]);
    let q_init = Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), 1, 1, {
        let mut c = vec![0x2a, 0xb7];
        c.extend_from_slice(&be2(p_init_m));
        c.push(0xb1);
        c
    });
    let bytes_q = a.build(q_idx, Some(p_idx), 0x0021, &[], &[q_m, q_init]);

    let q_init_nat = a.name_and_type("<init>", "()V");
    let q_init_m = a.methodref(q_idx, q_init_nat);
    let p_m_nat = a.name_and_type("m", "()I");
    let p_m_ref = a.methodref(p_idx, p_m_nat);
    let run_name = a.utf8("run");
    let run_desc = a.utf8("()I");
    let code: Vec<u8> = {
        let mut c = vec![0xbb];
        c.extend_from_slice(&be2(q_idx));
        c.push(0x59); // dup
        c.push(0xb7); // invokespecial PrivQ.<init>
        c.extend_from_slice(&be2(q_init_m));
        c.push(0xb6); // invokevirtual PrivP.m
        c.extend_from_slice(&be2(p_m_ref));
        c.push(0xac); // ireturn
        c
    };
    let ms = vec![Method::java(PUB_STATIC, run_name, run_desc, 2, 0, code)];
    let bytes_d = a.build(drv_idx, Some(obj_idx), 0x0031, &[], &ms);

    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert("hand/PrivP", bytes_p);
    loader.insert("hand/PrivQ", bytes_q);
    loader.insert("hand/PrivDrv", bytes_d);
    let mut m = Machine::new(Box::new(loader));
    assert_eq!(
        int_result(run(&mut m, "hand/PrivDrv", "run", "()I", &[])),
        1,
        "invokevirtual PrivP.m on a PrivQ receiver must select PrivP.m (=1): \
         a private method never participates in dispatch"
    );
}

/// `new` on an abstract class or interface throws InstantiationError without initializing the class
/// (JVMS 6.5 new).
#[test]
fn new_on_abstract_or_interface_never_initializes() {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let flag_idx = a.class("hand/Flag");
    let abs_idx = a.class("hand/Abs");
    let if_idx = a.class("hand/Iface");
    let conc_idx = a.class("hand/Conc");
    let drv_idx = a.class("hand/Drv");

    let v_name = a.utf8("v");
    let v_desc = a.utf8("I");
    let flag_field = common::Field {
        access: 0x0009,
        name_idx: v_name,
        desc_idx: v_desc,
    };
    let obj_nat = a.name_and_type("<init>", "()V");
    let obj_init = a.methodref(obj_idx, obj_nat);
    let init_name = a.utf8("<init>");
    let init_desc = a.utf8("()V");
    let flag_init = Method::java(0x0001, init_name, init_desc, 1, 1, vec![
        0x2a, 0xb7,
        (obj_init >> 8) as u8,
        (obj_init & 0xff) as u8,
        0xb1,
    ]);
    let bytes_flag = a.build(
        flag_idx,
        Some(obj_idx),
        0x0021,
        &[flag_field],
        &[flag_init],
    );

    let put_flag = |a: &mut Assembler, value: u8| -> Vec<u8> {
        let v_nat = a.name_and_type("v", "I");
        let fr = a.fieldref(flag_idx, v_nat);
        vec![0x10, value, 0xb3]
            .into_iter()
            .chain(be2(fr))
            .chain([0xb1])
            .collect()
    };

    let abs_init = Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), 1, 1, {
        let mut c = vec![0x2a, 0xb7];
        c.extend_from_slice(&be2(obj_init));
        c.push(0xb1);
        c
    });
    let abs_clinit = Method::java(
        0x0008,
        a.utf8("<clinit>"),
        a.utf8("()V"),
        1,
        0,
        put_flag(&mut a, 42),
    );
    // 0x0421 = public | ACC_SUPER | abstract.
    let bytes_abs = a.build(
        abs_idx,
        Some(obj_idx),
        0x0421,
        &[],
        &[abs_init, abs_clinit],
    );

    // 0x0600 = public | interface | abstract.
    let iface_clinit =
        Method::java(0x0008, a.utf8("<clinit>"), a.utf8("()V"), 1, 0, put_flag(&mut a, 43));
    let bytes_iface = a.build(if_idx, Some(obj_idx), 0x0600, &[], &[iface_clinit]);

    let conc_init = Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), 1, 1, {
        let mut c = vec![0x2a, 0xb7];
        c.extend_from_slice(&be2(obj_init));
        c.push(0xb1);
        c
    });
    let conc_clinit =
        Method::java(0x0008, a.utf8("<clinit>"), a.utf8("()V"), 1, 0, put_flag(&mut a, 44));
    let bytes_conc = a.build(
        conc_idx,
        Some(obj_idx),
        0x0021,
        &[],
        &[conc_init, conc_clinit],
    );

    let mk = |cls: u16| {
        let mut c = vec![0xbb];
        c.extend_from_slice(&be2(cls));
        c.push(0x57); // pop
        c.push(0x04); // iconst_1
        c.push(0xac); // ireturn
        c
    };
    let new_abs = Method::java(PUB_STATIC, a.utf8("newAbs"), a.utf8("()I"), 1, 0, mk(abs_idx));
    let new_iface =
        Method::java(PUB_STATIC, a.utf8("newIface"), a.utf8("()I"), 1, 0, mk(if_idx));
    let new_conc =
        Method::java(PUB_STATIC, a.utf8("newConc"), a.utf8("()I"), 1, 0, mk(conc_idx));
    let fr_v_nat = a.name_and_type("v", "I");
    let fr_v = a.fieldref(flag_idx, fr_v_nat);
    let read_flag = Method::java(PUB_STATIC, a.utf8("readFlag"), a.utf8("()I"), 1, 0, {
        let mut c = vec![0xb2];
        c.extend_from_slice(&be2(fr_v));
        c.push(0xac);
        c
    });
    let bytes_drv = a.build(
        drv_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[new_abs, new_iface, new_conc, read_flag],
    );

    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert("hand/Flag", bytes_flag);
    loader.insert("hand/Abs", bytes_abs);
    loader.insert("hand/Iface", bytes_iface);
    loader.insert("hand/Conc", bytes_conc);
    loader.insert("hand/Drv", bytes_drv);
    let mut m = Machine::new(Box::new(loader));

    let err = run(&mut m, "hand/Drv", "newAbs", "()I", &[])
        .expect_err("new on abstract must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::InstantiationError { .. })),
        "{err:?}"
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Drv", "readFlag", "()I", &[])),
        0,
        "the failed `new` must not run the abstract class's <clinit>"
    );

    let err = run(&mut m, "hand/Drv", "newIface", "()I", &[])
        .expect_err("new on interface must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::InstantiationError { .. })),
        "{err:?}"
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Drv", "readFlag", "()I", &[])),
        0,
        "the failed `new` must not run the interface's <clinit>"
    );

    assert_eq!(
        int_result(run(&mut m, "hand/Drv", "newConc", "()I", &[])),
        1
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Drv", "readFlag", "()I", &[])),
        44,
        "concrete `new` must initialize the class (JVMS 5.5)"
    );
}

/// javac multi-catch gives two rows the same start_pc, which JVMS 4.7.3 allows.
#[test]
fn multi_catch_fixture_loads_and_verifies() {
    let bytes = common::read_fixture("MultiCatch.class");
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert("exec/MultiCatch", bytes);
    let mut m = Machine::new(Box::new(loader));
    let entry = m
        .load_class("exec/MultiCatch")
        .unwrap_or_else(|e| panic!("multi-catch class must load and verify: {e:?}"));
    let run_method = entry
        .methods
        .iter()
        .find(|mm| mm.name == "run")
        .expect("run()");
    let table = &run_method.code.as_ref().expect("run has code").exception_table;
    assert_eq!(table.len(), 2, "two catch rows expected");
    assert_eq!(
        table[0].start_pc(),
        table[1].start_pc(),
        "multi-catch rows share the try range's start_pc"
    );
    assert_ne!(table[0].handler_pc(), table[1].handler_pc());
}

/// A wrong-kind operand is `ClassCastException` for both checkcast and instanceof.
#[test]
fn nonref_operand_is_cce_for_both_type_opcodes() {
    let mut a = Assembler::new();
    let this_idx = a.class("hand/BadTypeof");
    let obj_idx = a.class("java/lang/Object");
    let code: Vec<u8> = vec![0x10, 0x07, 0xc1]
        .into_iter()
        .chain(be2(obj_idx))
        .chain([0x57, 0x04, 0xac])
        .collect();
    let ms = vec![Method::java(PUB_STATIC, a.utf8("run"), a.utf8("()I"), 1, 0, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/BadTypeof", bytes);
    let err = run(&mut m, "hand/BadTypeof", "run", "()I", &[])
        .expect_err("instanceof on an int operand must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::ClassCastException { .. })),
        "{err:?}"
    );

    let mut a = Assembler::new();
    let this_idx = a.class("hand/BadCast2");
    let obj_idx = a.class("java/lang/Object");
    let code: Vec<u8> = vec![0x10, 0x07, 0xc0]
        .into_iter()
        .chain(be2(obj_idx))
        .chain([0x57, 0x04, 0xac])
        .collect();
    let ms = vec![Method::java(PUB_STATIC, a.utf8("run"), a.utf8("()I"), 1, 0, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/BadCast2", bytes);
    let err = run(&mut m, "hand/BadCast2", "run", "()I", &[])
        .expect_err("checkcast on an int operand must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::ClassCastException { .. })),
        "{err:?}"
    );
}

fn be2(v: u16) -> Vec<u8> {
    vec![(v >> 8) as u8, (v & 0xff) as u8]
}

/// Array descriptors nest up to the UTF8 length limit, so recursion on `[` is capped and throws
/// `StackOverflowError`.
#[test]
fn deep_array_descriptors_fault_cleanly() {
    let comp = format!("{}I", "[".repeat(599)); // anewarray element
    let target = format!("{}I", "[".repeat(600)); // = the runtime type
    let mut a = Assembler::new();
    let this_idx = a.class("hand/DeepArr");
    let obj_idx = a.class("java/lang/Object");
    let comp_idx = a.class(&comp);
    let target_idx = a.class(&target);
    let code: Vec<u8> = vec![0x10, 0x01, 0xbd]
        .into_iter()
        .chain(be2(comp_idx))
        .chain([0xc1])
        .chain(be2(target_idx))
        .chain([0xac])
        .collect();
    let ms = vec![Method::java(PUB_STATIC, a.utf8("run"), a.utf8("()I"), 2, 1, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/DeepArr", bytes);
    let err = run(&mut m, "hand/DeepArr", "run", "()I", &[])
        .expect_err("600-deep instanceof must fault, not recurse natively");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "{err:?}"
    );

    let mut nested = "I".to_string();
    for _ in 0..600 {
        nested = format!("L[{nested};");
    }
    let mut a = Assembler::new();
    let this_idx = a.class("hand/DeepResolve");
    let obj_idx = a.class("java/lang/Object");
    let nested_idx = a.class(&nested);
    let code: Vec<u8> = vec![0x10, 0x01, 0xbd]
        .into_iter()
        .chain(be2(nested_idx))
        .chain([0x57, 0x04, 0xac])
        .collect();
    let ms = vec![Method::java(PUB_STATIC, a.utf8("run"), a.utf8("()I"), 2, 1, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/DeepResolve", bytes);
    let err = run(&mut m, "hand/DeepResolve", "run", "()I", &[])
        .expect_err("600 nested L-wrappers name no class");
    assert!(
        matches!(err, VmError::Java(JavaFault::NoClassDefFoundError { .. })),
        "{err:?}"
    );

    let comp = format!("{}I", "[".repeat(99));
    let target = format!("{}I", "[".repeat(100));
    let mut a = Assembler::new();
    let this_idx = a.class("hand/ShallowArr");
    let obj_idx = a.class("java/lang/Object");
    let comp_idx = a.class(&comp);
    let target_idx = a.class(&target);
    let code: Vec<u8> = vec![0x10, 0x01, 0xbd]
        .into_iter()
        .chain(be2(comp_idx))
        .chain([0xc1])
        .chain(be2(target_idx))
        .chain([0xac])
        .collect();
    let ms = vec![Method::java(PUB_STATIC, a.utf8("run"), a.utf8("()I"), 2, 1, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/ShallowArr", bytes);
    assert_eq!(int_result(run(&mut m, "hand/ShallowArr", "run", "()I", &[])), 1);
}

fn build_with_rows(
    class: &str,
    name: &str,
    desc: &str,
    max_stack: u16,
    max_locals: u16,
    code: Vec<u8>,
    rows: &[(u16, u16, u16, u16)],
) -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class(class);
    let obj_idx = a.class("java/lang/Object");
    let n = a.utf8(name);
    let d = a.utf8(desc);
    let m = Method::java(PUB_STATIC, n, d, max_stack, max_locals, code).with_exceptions(rows);
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &[m])
}

#[test]
fn hostile_exception_tables_are_clean() {
    {
        let code = vec![0x01, 0xbf]; // aconst_null; athrow
        let bytes =
            build_with_rows("hand/BadHandler", "run", "()I", 1, 0, code, &[(0, 2, 9999, 0)]);
        let mut m = machine_with("hand/BadHandler", bytes);
        let err = m
            .load_class("hand/BadHandler")
            .expect_err("handler_pc out of range must be rejected at load");
        assert!(
            matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
            "{err:?}"
        );
    }
    {
        let code = vec![0x01, 0xbf];
        let bytes = build_with_rows("hand/BadRange", "run", "()I", 1, 0, code, &[(1, 1, 0, 0)]);
        let mut m = machine_with("hand/BadRange", bytes);
        let err = m
            .load_class("hand/BadRange")
            .expect_err("start_pc >= end_pc must be rejected at load");
        assert!(
            matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
            "{err:?}"
        );
    }
    {
        let mut a = Assembler::new();
        let this_idx = a.class("hand/BadCatch");
        let obj_idx = a.class("java/lang/Object");
        let int_idx = a.integer(42); // a CONSTANT_Integer, not a Class
        let code = vec![0x01, 0xbf];
        let m = Method::java(PUB_STATIC, a.utf8("run"), a.utf8("()I"), 1, 0, code)
            .with_exceptions(&[(0, 2, 0, int_idx)]);
        let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &[m]);
        let mut mach = machine_with("hand/BadCatch", bytes);
        let err = mach
            .load_class("hand/BadCatch")
            .expect_err("a non-Class catch_type must be rejected at load");
        assert!(
            matches!(err, VmError::Java(JavaFault::VerifyError { .. })),
            "{err:?}"
        );
    }
    // An unresolvable catch type raises NoClassDefFoundError when an exception reaches the row, not
    // at load.
    {
        let mut a = Assembler::new();
        let this_idx = a.class("hand/MissingCatch");
        let obj_idx = a.class("java/lang/Object");
        let missing_idx = a.class("hand/Missing"); // structurally a Class; not in the loader
        let code = vec![0x04, 0xbc, 0x0a, 0xbf, 0x10, 0x07, 0xac];
        let m = Method::java(PUB_STATIC, a.utf8("run"), a.utf8("()I"), 2, 0, code)
            .with_exceptions(&[(0, 4, 4, missing_idx)]);
        let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &[m]);
        let mut mach = machine_with("hand/MissingCatch", bytes);
        mach.load_class("hand/MissingCatch")
            .expect("a structurally valid table loads");
        let err = run(&mut mach, "hand/MissingCatch", "run", "()I", &[])
            .expect_err("a missing catch_type class must fault");
        assert!(
            matches!(err, VmError::Java(JavaFault::NoClassDefFoundError { .. })),
            "{err:?}"
        );
    }
    // The first matching row in table order wins (JVMS 2.10).
    {
        let code = vec![0x01, 0xbf, 0x10, 0x0a, 0xac, 0x10, 0x14, 0xac];
        let bytes = build_with_rows(
            "hand/Overlap",
            "run",
            "()I",
            2,
            0,
            code,
            &[(0, 2, 2, 0), (0, 2, 5, 0)],
        );
        let mut m = machine_with("hand/Overlap", bytes);
        assert_eq!(
            int_result(run(&mut m, "hand/Overlap", "run", "()I", &[])),
            10,
            "the first matching row must win"
        );
    }
}

/// An exception inside a jsr subroutine is matched at the throwing pc, not at the jsr (JVMS 2.10).
#[test]
fn jsr_subroutine_is_interruptible() {
    let code: Vec<u8> = vec![
        0xa8, 0x00, 0x09, // jsr +9      (pc 0..2)
        0x1b,             // iload_1     (pc 3)   cont
        0xac,             // ireturn     (pc 4)
        0x11, 0x00, 0x32, // sipush 50   (pc 5..7)  handler
        0xac,             // ireturn     (pc 8)
        0x3a, 0x03,       // astore 3    (pc 9..10) sub
        0x1a,             // iload_0     (pc 11)
        0x04,             // iconst_1    (pc 12)
        0x9f, 0x00, 0x07, // if_icmpeq +7 (pc 13..15) to pc 20
        0x04,             // iconst_1    (pc 16)
        0x3c,             // istore_1    (pc 17)
        0xa9, 0x03,       // ret 3       (pc 18..19)
        0x01,             // aconst_null (pc 20)   throw
        0xbf,             // athrow      (pc 21)
    ];
    assert_eq!(code.len(), 22);
    let bytes = build_with_rows("hand/JsrSub", "run", "(I)I", 3, 4, code, &[(9, 22, 5, 0)]);
    let mut m = machine_with("hand/JsrSub", bytes);
    assert_eq!(
        int_result(run(&mut m, "hand/JsrSub", "run", "(I)I", &[Value::Int(0)])),
        1
    );
    assert_eq!(
        int_result(run(&mut m, "hand/JsrSub", "run", "(I)I", &[Value::Int(1)])),
        50
    );
}

#[test]
fn uncaught_then_machine_reusable() {
    let mut a = Assembler::new();
    let this_idx = a.class("hand/Uncaught");
    let obj_idx = a.class("java/lang/Object");
    let boom_code: Vec<u8> = vec![0x04, 0xbc, 0x0a, 0xbf, 0xb1];
    let ok_code: Vec<u8> = vec![0x10, 0x2a, 0xac];
    let ms = vec![
        Method::java(PUB_STATIC, a.utf8("boomArr"), a.utf8("()V"), 2, 0, boom_code),
        Method::java(PUB_STATIC, a.utf8("ok"), a.utf8("()I"), 1, 0, ok_code),
    ];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/Uncaught", bytes);

    let err = run(&mut m, "hand/Uncaught", "boomArr", "()V", &[])
        .expect_err("an escaping throw must surface");
    match err {
        VmError::Thrown(ref t) => {
            assert_eq!(t.class_name, "[I", "{err:?}");
            assert_eq!(t.trace.len(), 1, "{err:?}");
            assert_eq!(t.trace[0].class, "hand/Uncaught");
            assert_eq!(t.trace[0].method, "boomArr");
            assert_eq!(t.trace[0].bci, 3, "the athrow's bytecode offset");
        }
        other => panic!("expected Thrown, got {other:?}"),
    }

    assert_eq!(
        int_result(run(&mut m, "hand/Uncaught", "ok", "()I", &[])),
        42
    );
}

fn rec_class_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("hand/Rec");
    let obj_idx = a.class("java/lang/Object");
    let nat = a.name_and_type("rec", "(I)I");
    let mr = a.methodref(this_idx, nat);
    let rec: Vec<u8> = [
        0x1a,                   // iload_0
        0x9a, 0x00, 0x05,       // ifne 6
        0x03,                   // iconst_0
        0xac,                   // ireturn
        0x1a,                   // iload_0
        0x04,                   // iconst_1
        0x64,                   // isub
        0xb8, (mr >> 8) as u8, (mr & 0xff) as u8, // invokestatic rec
        0xac,                   // ireturn
    ]
    .to_vec();
    let name_idx = a.utf8("rec");
    let desc_idx = a.utf8("(I)I");
    let ms = vec![Method::java(PUB_STATIC, name_idx, desc_idx, 2, 1, rec)];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

/// Recursion past the default call-depth cap must throw `StackOverflowError` before it reaches the
/// host guard page. A test thread has only 2 MB of stack.
#[test]
fn default_depth_cap_never_touches_the_host_stack() {
    let bytes = rec_class_bytes();
    let mut m = machine_with("hand/Rec", bytes);
    let depth = bdj_vm::interp::DEFAULT_MAX_CALL_DEPTH as i32 + 32;
    let err = run(&mut m, "hand/Rec", "rec", "(I)I", &[Value::Int(depth)])
        .expect_err("recursion past the default cap must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "{err:?}"
    );
    assert_eq!(
        int_result(run(&mut m, "hand/Rec", "rec", "(I)I", &[Value::Int(10)])),
        0
    );
}

/// A handler that re-enters its own row must fault (`HANDLER_ENTRY_CAP`), never spin. HotSpot hangs
/// on the first case and rejects the second at load.
#[test]
fn handler_reentry_spin_faults_cleanly() {
    fn spin_class(class: &str, code: Vec<u8>, row: (u16, u16, u16, u16)) -> Vec<u8> {
        let mut a = Assembler::new();
        let this_idx = a.class(class);
        let obj_idx = a.class("java/lang/Object");
        let ms = vec![
            Method::java(
                PUB_STATIC,
                a.utf8("run"),
                a.utf8("()I"),
                1,
                1,
                code,
            )
            .with_exceptions(&[row]),
            Method::java(PUB_STATIC, a.utf8("ok"), a.utf8("()I"), 1, 0, vec![0x10, 0x2a, 0xac]),
        ];
        a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
    }

    let case0: Vec<u8> = vec![
        0x01, // aconst_null
        0xbf, // athrow
        0x00, // nop
        0x00, // nop
        0x4b, // astore_0  handler
        0x2a, // aload_0
        0xbf, // athrow  rethrow inside the row's range
    ];
    let mut m = machine_with(
        "hand/Spin0",
        spin_class("hand/Spin0", case0, (0, 7, 4, 0)),
    );
    let err = run(&mut m, "hand/Spin0", "run", "()I", &[])
        .expect_err("a self-covering handler row must not spin");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "case 0: {err:?}"
    );
    assert_eq!(int_result(run(&mut m, "hand/Spin0", "ok", "()I", &[])), 42);

    // pc 3 is both the handler and the throwing pc.
    let case1: Vec<u8> = vec![
        0x01, // aconst_null
        0xbf, // athrow     (NPE at pc 1 to handler 3)
        0x00, // nop
        0xbf, // athrow  handler == throwing pc
    ];
    let mut m1 = machine_with(
        "hand/Spin1",
        spin_class("hand/Spin1", case1, (0, 4, 3, 0)),
    );
    let err = run(&mut m1, "hand/Spin1", "run", "()I", &[])
        .expect_err("handler == throwing pc must not spin");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "case 1: {err:?}"
    );
    assert_eq!(int_result(run(&mut m1, "hand/Spin1", "ok", "()I", &[])), 42);
}

/// Only rows that cover their own handler count toward `HANDLER_ENTRY_CAP`, so an ordinary catch
/// loop can run past it.
#[test]
fn catch_loop_past_old_cap_is_ordinary_java() {
    let code: Vec<u8> = vec![
        0x1a,             // iload_0        pc 0
        0x9e, 0x00, 0x0e, // ifle 15        pc 1
        0x01,             // aconst_null    pc 4
        0xbf,             // athrow         pc 5
        0x84, 0x01, 0x01, // iinc 1, 1      pc 6  handler (s++)
        0x84, 0x00, 0xff, // iinc 0, -1     pc 9   (n--)
        0xa7, 0xff, 0xf4, // goto 0         pc 12  (12 - 12 = 0)
        0x1b,             // iload_1        pc 15
        0xac,             // ireturn        pc 16
    ];
    // The handler pc equals end_pc, so it is outside the row, as javac emits it.
    let row = (4u16, 6u16, 6u16, 0u16);
    let mut a = Assembler::new();
    let this_idx = a.class("hand/CatchLoop");
    let obj_idx = a.class("java/lang/Object");
    let ms = vec![Method::java(
        PUB_STATIC,
        a.utf8("loop"),
        a.utf8("(I)I"),
        1,
        2,
        code,
    )
    .with_exceptions(&[row])];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut m = machine_with("hand/CatchLoop", bytes);
    assert_eq!(
        int_result(run(&mut m, "hand/CatchLoop", "loop", "(I)I", &[Value::Int(500)])),
        500
    );
    assert_eq!(
        int_result(run(&mut m, "hand/CatchLoop", "loop", "(I)I", &[Value::Int(1000)])),
        1000
    );
}

#[test]
fn float_and_double_remainder() {
    let bytes = build_class(
        "hand/Rem",
        &[
            ("f", "(FF)F", 2, 2, vec![0x22, 0x23, 0x72, 0xae]),
            ("d", "(DD)D", 4, 4, vec![0x26, 0x28, 0x73, 0xaf]),
        ],
    );
    let mut m = machine_with("hand/Rem", bytes);
    for (a, b, want) in [(5.5, 2.0, 1.5), (-5.5, 2.0, -1.5), (5.5, f32::INFINITY, 5.5)] {
        let f = run(&mut m, "hand/Rem", "f", "(FF)F", &[Value::Float(a), Value::Float(b)]);
        assert_eq!(f, Ok(Some(Value::Float(want))), "{a} % {b}");
        let args = [Value::Double(a.into()), Value::Double(b.into())];
        let d = run(&mut m, "hand/Rem", "d", "(DD)D", &args);
        assert_eq!(d, Ok(Some(Value::Double(want.into()))), "{a} % {b}");
    }
    let nan = run(&mut m, "hand/Rem", "f", "(FF)F", &[Value::Float(1.0), Value::Float(0.0)]);
    assert!(matches!(nan, Ok(Some(Value::Float(v))) if v.is_nan()), "{nan:?}");
}
