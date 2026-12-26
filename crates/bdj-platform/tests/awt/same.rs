use crate::support::harness;

fn check(class: &str, want: &str) {
    let mut h = harness();
    if let Err(e) = h.machine.invoke_static(&format!("awt/{class}"), "run", "()V", &[]) {
        panic!("{e:?}\n{}", h.captured());
    }
    let got = h.captured();
    let lines = got.lines().zip(want.lines()).enumerate();
    let wrong: Vec<_> = lines.filter(|(_, (got, want))| got != want).take(20).collect();
    assert!(wrong.is_empty(), "{class}, ours and a JDK's: {wrong:#?}");
    assert_eq!(got.lines().count(), want.lines().count(), "{class}");
}

macro_rules! same_as_a_jdk {
    ($($test:ident $class:literal,)+) => {$(
        #[test]
        fn $test() {
            check($class, include_str!(concat!("jdk/", $class, ".txt")));
        }
    )+};
}

same_as_a_jdk! {
    geometry_and_colours "SameGeometry",
    components_and_containers "SameComponents",
    events_and_multicasters "SameEvents",
    images "SameImages",
    layouts "SameLayouts",
}
