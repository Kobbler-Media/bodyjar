//! The fast tier against the checked interpreter: same results, same faults, same
//! step counts.

mod common;

use bdj_vm::{Machine, Value, VmError};
use common::{expected_table, fixture_machine};

fn outcome(r: Result<Option<Value>, VmError>) -> String {
    match r {
        Ok(Some(Value::Ref(r))) => format!("ref null={}", r.is_null()),
        Ok(v) => format!("{v:?}"),
        Err(VmError::Thrown(t)) => format!("thrown {} {:?}", t.class_name, t.trace),
        Err(e) => format!("{e:?}"),
    }
}

fn run(checked: bool, budget: Option<u64>, class: &str, method: &str, desc: &str, args: &[Value]) -> (String, u64) {
    let mut m: Machine = fixture_machine();
    m.set_checked_only(checked);
    m.set_step_budget(budget);
    let out = m.invoke_static(class, method, desc, args);
    (outcome(out), m.steps_executed())
}

fn argument(ty: &bdj_classfile::Type, text: &str) -> Option<Value> {
    match ty {
        bdj_classfile::Type::Int => text.parse().ok().map(Value::Int),
        bdj_classfile::Type::Long => text.parse().ok().map(Value::Long),
        _ => None,
    }
}

/// Every golden row that takes only ints, longs or nothing.
#[test]
fn golden_rows_agree_step_for_step() {
    let mut wrong = Vec::new();
    let mut compared = 0;
    for row in expected_table().keys() {
        let mut words = row.split(' ');
        let (class, method) = words.next().unwrap().split_once('.').unwrap();
        let words: Vec<&str> = words.collect();
        let class = if class == "Bench" { format!("bench/{class}") } else { format!("exec/{class}") };
        let mut probe = fixture_machine();
        let Ok(entry) = probe.load_class(&class) else { continue };
        for m in entry.methods.iter().filter(|m| m.name == method && m.parsed.params().len() == words.len()) {
            let args: Option<Vec<Value>> = m.parsed.params().iter().zip(&words).map(|(t, w)| argument(t, w)).collect();
            let Some(args) = args else { continue };
            let fast = run(false, None, &class, method, &m.descriptor, &args);
            let checked = run(true, None, &class, method, &m.descriptor, &args);
            if fast != checked {
                wrong.push(format!("{row}: fast {fast:?}, checked {checked:?}"));
            }
            compared += 1;
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(compared > 100, "only {compared} rows compared");
}

#[test]
fn step_budgets_stop_both_tiers_at_the_same_count() {
    let args = [Value::Int(1000), Value::Int(12345)];
    for budget in [0, 1, 2, 17, 1000, 1023, 1024, 1025, 5000, 40_000] {
        let fast = run(false, Some(budget), "bench/Bench", "loop", "(II)J", &args);
        let checked = run(true, Some(budget), "bench/Bench", "loop", "(II)J", &args);
        assert_eq!(fast, checked, "budget {budget}");
    }
}
