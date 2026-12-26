//! The configured heap is a limit, not a cost: only memory in use is resident.
#![cfg(target_os = "linux")]

mod common;

use bdj_vm::Value;

fn resident_mib() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:")).unwrap();
    line.trim().trim_end_matches(" kB").parse::<usize>().unwrap() / 1024
}

#[test]
fn a_small_program_does_not_pay_for_the_whole_heap() {
    let before = resident_mib();
    let mut m = common::fixture_machine();
    common::install_corelib(&mut m);
    m.invoke_static("bench/Bench", "loop", "(II)J", &[Value::Int(100), Value::Int(1)]).unwrap();
    let used = resident_mib() - before;
    assert!(used < 32, "{used} MiB resident");
}
