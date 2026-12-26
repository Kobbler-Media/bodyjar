//! Waiting for an application to reach a state.

use bdj_platform::harness::Harness;
use bdj_platform::natutil;
use bdj_vm::{Value, VmError};

fn thrown(result: Result<Value, VmError>) -> String {
    match result {
        Err(VmError::Thrown(t)) => t.class_name,
        Err(VmError::Java(f)) => f.java_class().unwrap_or("?").to_string(),
        other => format!("{other:?}"),
    }
}

#[test]
fn an_interrupted_wait_lets_go_of_its_monitor() {
    let mut h = Harness::new(Vec::new());
    let transition = natutil::alloc(&mut h.machine, "org/bodyjar/Transition").unwrap();
    let transition = h.machine.globalize(transition).unwrap();
    natutil::fset(&mut h.machine, transition, "outcome", "I", Value::Int(-1)).unwrap();
    let me = h.machine.thread_table().current().unwrap();
    h.machine.interrupt(&me);
    let waited = h.machine.call_method(transition, "outcomeWithin", "(J)I", &[Value::Long(60_000)]);
    assert_eq!(thrown(waited), "java/lang/InterruptedException");
    // Only the owner of a monitor may notify.
    let notified = h.machine.call_method(transition, "notifyAll", "()V", &[]);
    assert_eq!(thrown(notified), "java/lang/IllegalMonitorStateException");
}
