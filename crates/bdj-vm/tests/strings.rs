//! Runs the string-valued `Strings` rows of `expected.txt`; `exec.rs` runs the int and fault
//! rows.

mod common;

use bdj_vm::{Machine, Value};
use common::{expected_table, fixture_machine, install_corelib, STRING_ROW_METHODS};

fn string_result(m: &mut Machine, v: Option<&Value>) -> String {
    match v {
        Some(Value::Ref(obj)) => {
            let units = m.str_units_of(*obj).expect("string content");
            bdj_vm::objects::str_from_utf16(&units)
        }
        other => panic!("expected a string reference, got {other:?}"),
    }
}

#[test]
fn golden_string_rows() {
    let expected = expected_table();
    let mut machine = fixture_machine();
    install_corelib(&mut machine);

    for m in STRING_ROW_METHODS {
        let key = format!("Strings.{m}");
        let wants = expected
            .get(&key)
            .unwrap_or_else(|| panic!("missing row {key:?} (run tests/fixtures/gen.sh)"));
        assert_eq!(wants.len(), 1, "row {key:?} must be unique");
        let want = &wants[0];
        let out = machine
            .invoke_static("exec/Strings", m, "()Ljava/lang/String;", &[])
            .unwrap_or_else(|e| panic!("{key:?}: {e}"));
        let got = string_result(&mut machine, out.as_ref());
        assert_eq!(
            &got, want,
            "row {key:?}: JVM said {want:?}, interpreter said {got:?}"
        );
    }

    // Every `Strings` row must be replayed here or in `exec.rs`.
    let int_rows = [
        "lengthProbe",
        "charProbe",
        "substringProbe",
        "equalsProbe",
        "identityProbe",
        "internProbe",
        "hashProbe",
        "indexProbe",
        "searchProbe",
        "compareProbe",
        "caseProbe",
        "emptyProbe",
        "valueOfProbe",
        "concatShapeProbe",
        "sbChainProbe",
        "sbBufferProbe",
        "charsProbe",
        "faultProbe",
    ];
    let mut unknown: Vec<&String> = Vec::new();
    for key in expected.keys() {
        let Some(method) = key.strip_prefix("Strings.").and_then(|m| m.split(' ').next()) else {
            continue;
        };
        if !STRING_ROW_METHODS.contains(&method) && !int_rows.contains(&method) {
            unknown.push(key);
        }
    }
    assert!(unknown.is_empty(), "unreplayed Strings rows: {unknown:?}");
}