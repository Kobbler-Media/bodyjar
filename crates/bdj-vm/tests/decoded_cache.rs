//! Instruction decoding as seen from running code: a warm run equals a cold one, and
//! a branch into the middle of an instruction faults at the pc it reaches, each time.

mod common;

use bdj_vm::{Machine, MapClassLoader, Trap, Value, VmError};
use common::{Assembler, Method};

fn int_machine(entries: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    for (name, bytes) in entries {
        loader.insert(name, bytes);
    }
    Machine::new(Box::new(loader))
}

/// `static int loop() { int s=0, i=1; for(;i<=10;i++) s+=i; return s; }`, so the loop body is
/// decoded once and replayed from the cache.
///
/// ```text
/// pc0:  0x03           iconst_0
/// pc1:  0x3b           istore_0
/// pc2:  0x04           iconst_1
/// pc3:  0x3c           istore_1
/// pc4:  0x1b           iload_1
/// pc5:  0x10 0x0a      bipush 10
/// pc7:  0xa3 0x00 0x0d if_icmpgt pc20
/// pc10: 0x1a           iload_0
/// pc11: 0x1b           iload_1
/// pc12: 0x60           iadd
/// pc13: 0x3b           istore_0
/// pc14: 0x84 0x01 0x01 iinc 1, 1
/// pc17: 0xa7 0xff 0xf3 goto pc4
/// pc20: 0x1a           iload_0
/// pc21: 0xac           ireturn
/// ```
#[test]
fn cached_decode_replays_live_decode() {
    let mut ab = Assembler::new();
    let cls = ab.class("t/DecLoop");
    let n_loop = ab.utf8("loop");
    let d_loop = ab.utf8("()I");
    let body: Vec<u8> = vec![
        0x03, 0x3b, 0x04, 0x3c,
        0x1b, 0x10, 0x0a,
        0xa3, 0x00, 0x0d,
        0x1a, 0x1b, 0x60, 0x3b,
        0x84, 0x01, 0x01,
        0xa7, 0xff, 0xf3,
        0x1a,
        0xac,
    ];
    let cls_bytes = ab.build(
        cls,
        None,
        0x0001,
        &[],
        &[Method::java(0x0009, n_loop, d_loop, 2, 2, body)],
    );
    let mut m = int_machine(vec![("t/DecLoop", cls_bytes)]);

    assert_eq!(
        m.invoke_static("t/DecLoop", "loop", "()I", &[])
            .expect("loop() executes"),
        Some(Value::Int(55)),
        "the live decode path must compute 1+..+10"
    );
    assert_eq!(
        m.invoke_static("t/DecLoop", "loop", "()I", &[])
            .expect("loop() executes (warm)"),
        Some(Value::Int(55)),
        "the cached decode path must replay the live decode exactly"
    );
}

/// A `goto` into the operand byte of another instruction. Loading never decodes that offset, so
/// the bad opcode faults only when execution reaches it, and again on every run.
///
/// ```text
/// pc0:  0x10 0xd0      bipush 0xd0
/// pc2:  0xa7 0xff 0xff goto pc1
/// pc5:  0xac           ireturn
/// ```
#[test]
fn hostile_decode_fault_fires_exactly() {
    let mut ab = Assembler::new();
    let cls = ab.class("t/DecTrunc");
    let n_bad = ab.utf8("bad");
    let d_bad = ab.utf8("()I");
    let body: Vec<u8> = vec![0x10, 0xd0, 0xa7, 0xff, 0xff, 0xac];
    let cls_bytes = ab.build(
        cls,
        None,
        0x0001,
        &[],
        &[Method::java(0x0009, n_bad, d_bad, 1, 0, body)],
    );
    let mut m = int_machine(vec![("t/DecTrunc", cls_bytes)]);
    // Fail instead of spinning if the fault is swallowed.
    m.set_step_budget(Some(10_000));

    let err = m
        .invoke_static("t/DecTrunc", "bad", "()I", &[])
        .expect_err("the mid-instruction target must fault");
    assert!(
        matches!(
            &err,
            VmError::Trap(Trap::InvalidOpcode { pc: 1, opcode: 0xd0 })
        ),
        "the decode fault must raise at the pc where it executes, \
         exactly as the uncached path raises it: {err:?}"
    );

    let err2 = m
        .invoke_static("t/DecTrunc", "bad", "()I", &[])
        .expect_err("the fault must fire identically on every execution");
    assert_eq!(
        format!("{err:?}"),
        format!("{err2:?}"),
        "a hostile trap point must fire exactly as before, every time"
    );
}