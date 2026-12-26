//! Dispatch throughput. Run in release mode; debug numbers mean nothing.
//!
//! ```text
//! cargo test --release -p bdj-vm --test bench -- --ignored --nocapture
//! ```
//!
//! The bytes per second figure is an estimate from the mean instruction width of `Bench.loop`.

mod common;

use std::time::Instant;

use bdj_vm::decoder::decode;
use bdj_vm::Value;

#[test]
#[ignore]
fn dispatch_throughput() {
    let mut machine = common::fixture_machine();

    const ITERS: i32 = 2_000_000;
    let t = Instant::now();
    let out = machine
        .invoke_static(
            "bench/Bench",
            "loop",
            "(II)J",
            &[Value::Int(ITERS), Value::Int(12345)],
        )
        .expect("Bench.loop");
    let elapsed = t.elapsed();
    let steps = machine.steps_executed();

    let expected = common::expected_table()["Bench.loop 100000 12345"][0].clone();
    let got = match out {
        Some(Value::Long(l)) => l.to_string(),
        other => panic!("expected long, got {other:?}"),
    };
    // The expected row is for 100k iterations, so run that size to check the result.
    let mut machine2 = common::fixture_machine();
    let golden = machine2
        .invoke_static(
            "bench/Bench",
            "loop",
            "(II)J",
            &[Value::Int(100_000), Value::Int(12345)],
        )
        .expect("Bench.loop golden");
    let golden_s = match golden {
        Some(Value::Long(l)) => l.to_string(),
        other => panic!("expected long, got {other:?}"),
    };
    assert_eq!(golden_s, expected, "Bench checksum drifted from golden");
    let _ = got;

    let bytes = common::read_fixture("Bench.class");
    let cf = bdj_classfile::parse(&bytes).expect("parse Bench");
    let code = cf
        .methods()
        .iter()
        .find(|m| {
            cf.constant_pool()
                .utf8(m.name_index())
                .is_some_and(|n| n == "loop")
        })
        .and_then(|m| {
            m.attributes().iter().find_map(|a| match a.value() {
                bdj_classfile::attribute::AttributeValue::Code(c) => Some(c.code().to_vec()),
                _ => None,
            })
        })
        .expect("Bench.loop code");
    let mut insns = 0u64;
    let mut pc = 0usize;
    while pc < code.len() {
        let (_, next) = decode(&code, pc, cf.major_version()).expect("decode");
        insns += 1;
        pc = next;
    }
    let mean_width = code.len() as f64 / insns as f64;
    let bytecodes = (steps as f64 * mean_width) as u64;

    let secs = elapsed.as_secs_f64();
    println!(
        "Bench.loop({ITERS}, 12345): {steps} instructions in {secs:.3}s \
         = {:.2}M insn/s; mean width {mean_width:.2} B \
         ≈ {:.2}M bytecode/s (estimated)",
        steps as f64 / secs / 1e6,
        bytecodes as f64 / secs / 1e6,
    );
    assert!(steps > 10_000_000, "only {steps} steps: measurement bogus");
}