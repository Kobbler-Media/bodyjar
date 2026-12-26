//! The fixtures answer as `java exec.Answers`, `java exec.Interfaces` and `java exec.Timers` do on
//! a JVM.

mod common;

use bdj_vm::resolve::ScopeId;
use bdj_vm::{Machine, Value};

/// A class whose `test(int)` answers questions.
struct Fixture {
    name: &'static str,
    classes: &'static [&'static str],
    /// What each question is about, and the JVM's answer.
    answers: &'static [(&'static str, &'static str)],
}

const ANSWERS: Fixture = Fixture {
    name: "Answers",
    classes: &["", "$Fails", "$Faults", "$Nested", "$Sub", "$Super", "$Throws", "$Throws2", "$Worse"],
    answers: &[
        (
            "instanceof",
            "110001100000 110111101100 110101100000 110001100001 100001100010 110001111000 \
             111001111000 111001111000 111001111000 100000100000 100000000000 ",
        ),
        ("checkcast", "101100 101101 101101 101100 001100 101110 111110 111110 111110 000100 000000 "),
        (
            "aastore",
            "11001100 11011100 11011100 11001110 10001100 11001100 11001101 11001101 11001101 10100100 10000000 ",
        ),
        (
            "an initializer throwing an exception",
            "java.lang.ExceptionInInitializerError null java.lang.IllegalStateException: bad; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Throws null; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Throws null; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Throws null; ",
        ),
        (
            "an initializer throwing an error",
            "exec.Answers$Worse worse null; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Fails null; ",
        ),
        (
            "a fault in an initializer",
            "java.lang.ExceptionInInitializerError null java.lang.ArithmeticException: / by zero; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Faults null; ",
        ),
        (
            "a superclass's initializer",
            "java.lang.ExceptionInInitializerError null java.lang.IllegalArgumentException; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Sub null; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Super null; ",
        ),
        (
            "an initializer using a class whose own fails",
            "java.lang.ExceptionInInitializerError null java.lang.RuntimeException: deep; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Nested null; \
             java.lang.NoClassDefFoundError Could not initialize class exec.Answers$Throws2 null; ",
        ),
        ("unpaired surrogates in constants", "d83d 61 de00 62 0 de00 d83d d83d de00 d83d dc00 falsetruetrue"),
        ("Thread.holdsLock", "falsetruetruetruefalsefalsenpe"),
    ],
};

const INTERFACES: Fixture = Fixture {
    name: "Interfaces",
    classes: &[
        "", "$Again", "$Asks", "$Base", "$Low", "$Mid", "$MidSide", "$MidTop", "$Own", "$Side", "$SideLowMid",
        "$SideMid", "$Top", "$TopMid", "$Under",
    ],
    answers: &[
        (
            "which default method wins",
            "Mid Mid Mid Mid Low<Mid Mid Mid Own<Mid Asks<Top, Mid Mid Mid Mid Low<Mid Mid Mid Own<Mid Asks<Top",
        ),
        ("static interface methods", "made"),
        ("arrays with dimensions left open", "2 3 null 7 2 null"),
    ],
};

const TIMERS: Fixture = Fixture {
    name: "Timers",
    classes: &["", "$1", "$Noted", "$Quits", "$Throws"],
    answers: &[
        ("when a fixed-rate task was due", "25 25 25 "),
        ("whether a fixed delay counts from the start of a run", "true true true "),
        ("when a late task was due", "true true"),
        ("a timer whose task throws", "refused 0"),
        ("TimerTask.cancel", "false true false true false 2"),
        ("wait with nanoseconds", "true done"),
    ],
};

fn machine(fixture: &Fixture, checked: bool, own_scope: bool) -> (Machine, ScopeId) {
    let mut m = common::fixture_machine();
    common::install_corelib(&mut m);
    m.attach_current_thread("main");
    m.set_checked_only(checked);
    let scope = if own_scope { m.open_scope(ScopeId::ROOT) } else { ScopeId::ROOT };
    let bytes = |c: &&str| {
        (format!("exec/{}{c}", fixture.name), common::read_fixture(&format!("{}{c}.class", fixture.name)))
    };
    m.add_host_classes_in(scope, fixture.classes.iter().map(bytes));
    (m, scope)
}

fn check(fixture: &Fixture) {
    let mut wrong = Vec::new();
    for (question, (what, expected)) in fixture.answers.iter().enumerate() {
        for (checked, own_scope) in [(false, false), (false, true), (true, false), (true, true)] {
            let (mut m, scope) = machine(fixture, checked, own_scope);
            let args = [Value::Int(question as i32)];
            let class = format!("exec/{}", fixture.name);
            let answer = match m.invoke_static_in(scope, &class, "test", "(I)Ljava/lang/String;", &args) {
                Ok(Some(Value::Ref(text))) => String::from_utf16(&m.str_units_of(text).unwrap()).unwrap(),
                other => format!("{other:?}"),
            };
            if answer != *expected {
                wrong.push(format!("{what}, checked {checked}, own scope {own_scope}:\n  {answer}\n  {expected}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn answers_are_those_of_a_jvm() {
    check(&ANSWERS);
}

#[test]
fn interfaces_are_those_of_a_jvm() {
    check(&INTERFACES);
}

#[test]
fn timers_are_those_of_a_jvm() {
    check(&TIMERS);
}
