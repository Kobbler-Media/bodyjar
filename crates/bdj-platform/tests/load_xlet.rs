//! `newXlet()` creates a new xlet on every call, so state read from its result is not that of the
//! running xlet.

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_vm::Value;

const XLET: &str = "awt/SceneXlet";

fn spec() -> AppSpec {
    AppSpec {
        oid: 1,
        aid: 7,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: Vec::new(),
        scope: None,
    }
}

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![("awt/SceneXlet", include_bytes!("awt/classes/awt/SceneXlet.class").to_vec())]
}

#[test]
fn new_xlet_mints_a_fresh_instance_per_call() {
    let mut h = Harness::new(fixture_classes());
    let ctx = h.load_app(&spec());

    let mint = |h: &mut Harness| -> bdj_vm::mem::JRef {
        match h
            .machine
            .call_method(ctx, "newXlet", "()Ljavax/tv/xlet/Xlet;", &[])
        {
            Ok(Value::Ref(r)) => r,
            Ok(other) => panic!("newXlet returned {other:?}, expected a Ref"),
            Err(e) => panic!("newXlet faulted: {e:?}"),
        }
    };

    let a = mint(&mut h);
    let b = mint(&mut h);
    assert!(!a.is_null(), "the first mint was null");
    assert!(!b.is_null(), "the second mint was null");
    assert_ne!(
        a, b,
        "newXlet returned the same instance twice"
    );

    for r in [a, b] {
        let name = h
            .machine
            .runtime_type_name(r)
            .unwrap_or_else(|e| panic!("runtime_type_name({r:?}) faulted: {e:?}"));
        assert_eq!(name, XLET);
    }
}