//! Class loading at run time. The fixtures are rebuilt with gen.sh.

use std::sync::Arc;
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::MockNavigator;
use bdj_vm::resolve::ScopeId;
use bdj_vm::MemoryVfs;

const WAIT: Duration = Duration::from_secs(60);

macro_rules! class {
    ($name:literal) => {
        ($name, include_bytes!(concat!("classes/", $name, ".class")).to_vec())
    };
}

/// Run an application in a scope of its own until it prints "done".
fn run(h: &mut Harness, xlet_class: &str, classes: Vec<(&str, Vec<u8>)>) {
    let scope = h.machine.open_scope(ScopeId::ROOT);
    h.machine.add_host_classes_in(scope, classes);
    let ctx = h.load_app(&AppSpec {
        oid: 1,
        aid: 2,
        xlet_class: xlet_class.to_string(),
        home: "/bd/home".to_string(),
        args: Vec::new(),
        scope: Some(scope),
    });
    h.init_app(ctx);
    h.start_app(ctx);
    assert!(h.wait_for(|h| h.captured().lines().any(|l| l == "done"), WAIT), "{}", h.captured());
}

#[test]
fn library_code_handles_arrays_of_an_applications_types() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/loading/classes/loading");
    let mut classes = Vec::new();
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let name = format!("loading/{}", path.file_stem().unwrap().to_str().unwrap());
        if name.starts_with("loading/ArraysXlet") {
            classes.push((name, std::fs::read(path).unwrap()));
        }
    }
    let mut h = Harness::new(vec![]);
    h.open(Arc::new(std::sync::Mutex::new(MockNavigator::new())));
    run(&mut h, "loading/ArraysXlet", classes.iter().map(|(n, b)| (n.as_str(), b.clone())).collect());
    let out = h.captured();
    let wrong: Vec<_> = out.lines().filter(|l| !l.ends_with(": true") && *l != "done").collect();
    assert!(wrong.is_empty() && out.lines().count() > 20, "{wrong:#?}\n{out}");
}

#[test]
fn an_application_loads_classes_from_jars_directories_and_bytes() {
    let mut h = Harness::new(vec![]);
    h.open(Arc::new(std::sync::Mutex::new(MockNavigator::new())));
    let files = Arc::new(MemoryVfs::new());
    for root in ["/disc/00002.jar!/", "/plugins/", "/bd/home/plugins/"] {
        for (name, bytes) in [class!("plug/Plug"), class!("plug/Helper"), class!("loading/Greeter")] {
            files.insert(&format!("{root}{name}.class"), bytes);
        }
        files.insert(&format!("{root}plug/note.txt"), b"A".to_vec());
        files.insert(&format!("{root}plug/words.properties"), b"word=spoken".to_vec());
        files.insert(&format!("{root}broken/Broken.class"), b"not a class".to_vec());
    }
    h.machine.set_vfs(files);

    let app = vec![class!("loading/LoaderXlet"), class!("loading/LoaderXlet$Own"), class!("loading/Greeter")];
    run(&mut h, "loading/LoaderXlet", app);

    let mut want = vec![
        "loader true true true true".to_string(),
        "platform null null".to_string(),
        "same true true".to_string(),
        "package loading".to_string(),
        "from file:/bd/home/ null".to_string(),
        "primitive null array false".to_string(),
    ];
    for (how, place) in [("dvb jar", "disc/00002.jar"), ("dvb directory", "plugins/"), ("url", "disc/00002.jar")] {
        want.push(format!("{how}: hello from the plug-in 65"));
        want.push(format!("{how}: true true true true true java.lang.Object"));
        want.push(format!("{how}: true"));
        want.push(format!("{how}: true null"));
        want.push(format!("{how}: file:/{place} spoken"));
    }
    want.extend(
        ["own: true true", "not found plug.Missing", "not found ", "bad broken.Broken", "not the application's", "done"]
            .map(String::from),
    );
    assert_eq!(h.captured().lines().collect::<Vec<_>>(), want);
}
