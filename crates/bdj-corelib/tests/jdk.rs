//! Holds the core library to what a real JDK answered for the same compiled
//! fixtures (`fixtures/gen.sh` records `expected.txt`).

use std::path::Path;
use std::sync::{Arc, Mutex};

use bdj_vm::{Machine, MapClassLoader, MemoryVfs, Value};

fn fixtures() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"))
}

fn machine() -> Machine {
    let mut loader = MapClassLoader::new();
    for entry in std::fs::read_dir(fixtures().join("classes/fix")).expect("compiled fixtures") {
        let path = entry.expect("entry").path();
        let name = path.file_stem().expect("name").to_string_lossy().into_owned();
        loader.insert(format!("fix/{name}"), std::fs::read(&path).expect("class file"));
    }
    let mut machine = bdj_corelib::new_machine(Box::new(loader));
    machine.set_vfs(Arc::new(MemoryVfs::new()));
    machine.set_property("fixture.base".to_string(), "/base".to_string());
    machine.attach_current_thread("main");
    machine
}

fn escape(units: &[u16]) -> String {
    units
        .iter()
        .map(|&u| match u8::try_from(u) {
            Ok(b) if (b' '..127).contains(&b) && b != b'\\' => char::from(b).to_string(),
            _ => format!("\\u{u:04x}"),
        })
        .collect()
}

/// What a fixture method answers here, if not `want`.
fn differs(class: &str, method: &str, want: &str) -> Option<String> {
    let mut machine = machine();
    let result = machine.invoke_static(&format!("fix/{class}"), method, "()Ljava/lang/String;", &[]);
    let got = match result {
        Ok(Some(Value::Ref(s))) if !s.is_null() => escape(&machine.str_units_of(s).expect("a String")),
        other => format!("{other:?}"),
    };
    machine.detach_current_thread();
    (got != want).then(|| format!("{class}.{method}\n  jdk:     {want}\n  corelib: {got}"))
}

/// The classes run on separate threads of the test harness, and their methods on threads of their own.
fn check(class: &str) {
    let expected = std::fs::read_to_string(fixtures().join("expected.txt")).expect("expected.txt");
    let prefix = format!("{class}.");
    let methods: Vec<_> = expected
        .lines()
        .filter_map(|l| l.strip_prefix(&prefix))
        .map(|l| l.split_once('=').expect("method=value"))
        .collect();
    assert!(!methods.is_empty(), "no expectations for {class}");
    let failures: Vec<_> = std::thread::scope(|s| {
        let runs: Vec<_> = methods.iter().map(|(m, want)| s.spawn(move || differs(class, m, want))).collect();
        runs.into_iter().filter_map(|run| run.join().expect("no panic")).collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

macro_rules! families {
    ($($test:ident => $class:literal),* $(,)?) => { $(
        #[test]
        fn $test() {
            check($class);
        }
    )* };
}

families! {
    strings => "Strings",
    lang => "Lang",
    threads => "Threads",
    lists => "Lists",
    maps => "Maps",
    dates => "Dates",
    streams => "Streams",
    files => "Files",
    net => "Net",
    zips => "Zips",
    security => "Security",
    texts => "Texts",
    core => "Core",
    beans => "Beans",
    big_numbers => "BigNumbers",
    crypto => "Crypto",
    uris => "Uris",
    prose => "Prose",
    serial => "Serial",
    bundles => "Bundles",
    locals => "Locals",
    reflect => "Reflect",
    trees => "Trees",
    readers => "Readers",
    zones => "Zones",
    archives => "Archives",
    regexes => "Regexes",
    numbers => "Numbers",
    nulls => "Nulls",
    shuffles => "Shuffles",
}

/// `fix.Offline` is where the runtime means to differ from a JDK.
#[test]
fn the_machine_has_locators_but_no_network() {
    let closed = "java.net.BindException java.net.BindException java.net.BindException \
        java.net.ConnectException java.net.BindException java.net.NoRouteToHostException \
        java.net.SocketException returned false java.net.ConnectException ";
    for (method, want) in [
        (
            "locators",
            "trueSOUND:07-1 truePLAYLIST:00800.ITEM:00001-1 trueJAR:00001-1/a.txt true-1/x \
             |java.io.IOException|true",
        ),
        ("sockets", closed),
    ] {
        let mut machine = machine();
        let result = machine.invoke_static("fix/Offline", method, "()Ljava/lang/String;", &[]);
        let Ok(Some(Value::Ref(got))) = result else { panic!("{method}: {result:?}") };
        assert_eq!(escape(&machine.str_units_of(got).expect("a String")), want, "{method}");
        machine.detach_current_thread();
    }
}

/// Those that memory of failures does not make short give up instead.
#[test]
fn no_pattern_runs_for_ever() {
    let mut machine = machine();
    let result = machine.invoke_static("fix/Runaway", "bounded", "()Ljava/lang/String;", &[]);
    let Ok(Some(Value::Ref(got))) = result else { panic!("{result:?}") };
    assert_eq!(
        escape(&machine.str_units_of(got).expect("a String")),
        "returned false returned false returned true returned false java.lang.StackOverflowError \
         returned false java.lang.StackOverflowError "
    );
    machine.detach_current_thread();
}

#[test]
fn an_exception_nobody_handles_is_printed() {
    let printed = Arc::new(Mutex::new(String::new()));
    let sink = Arc::clone(&printed);
    let mut machine = machine();
    machine.set_output_sink(Arc::new(Arc::new(move |text: &str| sink.lock().unwrap().push_str(text))));
    machine
        .invoke_static("fix/Threads", "unhandled", "()Ljava/lang/String;", &[])
        .expect("the starting thread is unaffected");
    machine.detach_current_thread();
    let printed = printed.lock().unwrap();
    assert!(
        printed.starts_with("Exception in thread \"loner\" java.lang.IllegalStateException"),
        "{printed:?}"
    );
}
