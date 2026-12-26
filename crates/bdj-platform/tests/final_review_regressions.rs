//! Regression tests run on the harness, without a disc or a JVM.

use bdj_platform::harness::Harness;
use bdj_platform::{gui, natutil};
use bdj_vm::mem::JRef;
use bdj_vm::Value;

fn object(h: &mut Harness) -> JRef {
    natutil::alloc(&mut h.machine, "java/lang/Object").expect("allocate Object")
}

#[test]
fn object_identity_natives_resolve_through_the_harness_stub() {
    let mut h = Harness::new(vec![]);
    let a = object(&mut h);
    let b = object(&mut h);

    let hash = h
        .machine
        .call_method(a, "hashCode", "()I", &[])
        .expect("Object.hashCode resolves");
    assert!(matches!(hash, Value::Int(_)));
    let hash_again = h
        .machine
        .call_method(a, "hashCode", "()I", &[])
        .expect("Object.hashCode is stable");
    assert_eq!(hash, hash_again);

    let self_equal = h
        .machine
        .call_method(a, "equals", "(Ljava/lang/Object;)Z", &[Value::Ref(a)])
        .expect("Object.equals(self)");
    assert_eq!(self_equal, Value::Int(1));
    let other_equal = h
        .machine
        .call_method(a, "equals", "(Ljava/lang/Object;)Z", &[Value::Ref(b)])
        .expect("Object.equals(other)");
    assert_eq!(other_equal, Value::Int(0));
    let null_equal = h
        .machine
        .call_method(a, "equals", "(Ljava/lang/Object;)Z", &[Value::Ref(JRef::NULL)])
        .expect("Object.equals(null)");
    assert_eq!(null_equal, Value::Int(0));

    let text = h
        .machine
        .call_method(a, "toString", "()Ljava/lang/String;", &[])
        .expect("Object.toString resolves");
    let Value::Ref(text) = text else {
        panic!("Object.toString returned a non-reference");
    };
    let units = h.machine.str_units_of(text).expect("toString units");
    let text = String::from_utf16_lossy(&units);
    assert!(text.contains("java.lang.Object@"), "unexpected toString: {text}");
}

fn context_record(globals: Vec<JRef>) -> bdj_platform::session::CtxRecord {
    bdj_platform::session::CtxRecord {
        oid: 1,
        aid: 2,
        group_name: "final-review-context".to_string(),
        home: String::new(),
        xlet_class: String::new(),
        args: Vec::new(),
        scope: bdj_vm::resolve::ScopeId::ROOT,
        signature: bdj_platform::signing::SignatureStatus::Unsigned,
        prf: Vec::new(),
        released: false,
        callback_q: JRef::NULL,
        media_q: JRef::NULL,
        user_q: JRef::NULL,
        awt_q: JRef::NULL,
        group: JRef::NULL,
        proxy: None,
        tv_timer: None,
        globals,
    }
}

#[test]
fn session_listener_removal_demotes_and_allows_collection() {
    let mut h = Harness::new(vec![]);
    let owner = object(&mut h);
    let listener = object(&mut h);

    // A second registration must not add a second root.
    h.session.add_listener(&mut h.machine, owner, listener);
    h.session.add_listener(&mut h.machine, owner, listener);
    assert!(h.machine.memory().handles().is_global(listener));

    h.session.remove_listener(owner, listener);
    let still_global = h.machine.memory().handles().is_global(listener);

    // A direct collection, so that no Java frame can keep the listener alive.
    h.machine.memory_mut().collect_with_reclaim(&[]);
    assert!(!still_global, "removed listener remained a GC global");
    assert!(
        h.machine.obj_addr(listener).is_err(),
        "removed listener survived the forced collect"
    );
}

#[test]
fn session_replace_and_repeated_removal_demote_and_collect() {
    let mut h = Harness::new(vec![]);
    let old_title = object(&mut h);
    let new_title = object(&mut h);
    h.session.set_title_context(&mut h.machine, Some(old_title));
    h.session.set_title_context(&mut h.machine, Some(new_title));
    assert!(!h.machine.memory().handles().is_global(old_title));
    assert!(h.machine.memory().handles().is_global(new_title));
    h.session.set_title_context(&mut h.machine, None);
    assert!(!h.machine.memory().handles().is_global(new_title));

    let old_status = object(&mut h);
    let new_status = object(&mut h);
    h.session.set_status(&mut h.machine, Some(old_status));
    h.session.set_status(&mut h.machine, Some(new_status));
    assert!(!h.machine.memory().handles().is_global(old_status));
    assert!(h.machine.memory().handles().is_global(new_status));
    h.session.set_status(&mut h.machine, None);
    assert!(!h.machine.memory().handles().is_global(new_status));

    let mut removed = vec![old_title, new_title, old_status, new_status];
    for _ in 0..3 {
        let owner = object(&mut h);
        let listener = object(&mut h);
        h.session.add_listener(&mut h.machine, owner, listener);
        h.session.add_listener(&mut h.machine, owner, listener);
        assert!(h.machine.memory().handles().is_global(owner));
        assert!(h.machine.memory().handles().is_global(listener));
        h.session.remove_listener(owner, listener);
        assert!(!h.machine.memory().handles().is_global(owner));
        assert!(!h.machine.memory().handles().is_global(listener));
        removed.extend([owner, listener]);
    }

    h.machine.memory_mut().collect_with_reclaim(&[]);
    for root in removed {
        assert!(
            h.machine.obj_addr(root).is_err(),
            "removed session root {root:?} survived forced collection"
        );
    }
}

#[test]
fn app_state_listener_is_rooted_without_prior_context() {
    let mut h = Harness::new(vec![]);
    let proxy = object(&mut h);
    let listener = object(&mut h);

    // No context exists yet.
    h.session
        .add_app_state_listener(&mut h.machine, proxy, listener);
    assert!(
        h.machine.memory().handles().is_global(listener),
        "app-state listener was stored without a root"
    );
    h.session.remove_app_state_listener(proxy, listener);
    assert!(!h.machine.memory().handles().is_global(listener));
}

#[test]
fn shared_listener_root_demotes_only_after_last_removal() {
    let mut h = Harness::new(vec![]);
    let proxy = object(&mut h);
    let listener = object(&mut h);
    h.session
        .add_app_state_listener(&mut h.machine, proxy, listener);
    h.session.add_status_listener(&mut h.machine, listener);

    h.session.remove_app_state_listener(proxy, listener);
    assert!(h.machine.memory().handles().is_global(listener));
    h.session.remove_status_listener(listener);
    assert!(!h.machine.memory().handles().is_global(listener));
}

#[test]
fn context_release_preserves_shared_session_root() {
    let mut h = Harness::new(vec![]);
    let ctx = object(&mut h);
    let shared = object(&mut h);
    let owner = object(&mut h);

    // The context and the listener table hold the same handle. Releasing the context must not drop
    // the listener's root.
    h.machine
        .promote_global(shared)
        .expect("context global root");
    h.session
        .insert_context(&mut h.machine, ctx, context_record(vec![ctx, shared]));
    h.session.add_listener(&mut h.machine, owner, shared);

    let removed = h.session.remove_context(ctx).expect("remove context");
    // The cleanup `app::context::release` does.
    for root in &removed.globals {
        h.machine
            .memory()
            .demote_global(*root)
            .expect("context global demotion");
    }
    assert!(
        h.machine.memory().handles().is_global(shared),
        "context teardown demoted a listener-owned root"
    );

    h.session.remove_listener(owner, shared);
    assert!(
        !h.machine.memory().handles().is_global(shared),
        "last listener removal did not demote the shared root"
    );
}

#[test]
fn context_release_prunes_all_listener_tables() {
    let mut h = Harness::new(vec![]);
    let ctx = object(&mut h);
    let owner = object(&mut h);
    let proxy = object(&mut h);
    let other_listener = object(&mut h);
    let mut record = context_record(vec![ctx]);
    record.proxy = Some(proxy);
    h.session.insert_context(&mut h.machine, ctx, record);
    h.session.add_status_record(&mut h.machine, owner, ctx);
    h.session.add_listener(&mut h.machine, owner, ctx);
    h.session.add_app_state_listener(&mut h.machine, proxy, ctx);
    h.session
        .add_app_state_listener(&mut h.machine, proxy, other_listener);

    let removed = h.session.remove_context(ctx).expect("remove context");
    for root in &removed.globals {
        h.machine
            .memory()
            .demote_global(*root)
            .expect("context global demotion");
    }
    assert!(h.session.status_records().is_empty());
    assert!(h.session.listeners(&h.machine, owner).is_empty());
    assert!(h.session.app_state_listeners(&h.machine, proxy).is_empty());
    assert!(!h.machine.memory().handles().is_global(ctx));
    assert!(!h.machine.memory().handles().is_global(other_listener));
}

#[test]
fn gui_shutdown_releases_the_scene_and_allows_another() {
    let mut h = Harness::new(vec![]);
    let default_scene = |h: &mut Harness| {
        let factory = h
            .machine
            .invoke_static(
                "org/havi/ui/HSceneFactory",
                "getInstance",
                "()Lorg/havi/ui/HSceneFactory;",
                &[],
            )
            .expect("factory");
        let Some(Value::Ref(factory)) = factory else { panic!("no factory") };
        let scene = h
            .machine
            .call_method(factory, "getDefaultHScene", "()Lorg/havi/ui/HScene;", &[])
            .expect("scene");
        let Value::Ref(scene) = scene else { panic!("no scene") };
        scene
    };
    let scene = default_scene(&mut h);
    assert_eq!(default_scene(&mut h), scene);
    assert!(h.machine.memory().handles().is_global(scene));

    gui::shutdown(&h.session);
    assert!(!h.machine.memory().handles().is_global(scene));
    h.machine.memory_mut().collect_with_reclaim(&[]);
    assert!(h.machine.obj_addr(scene).is_err());
    let next = default_scene(&mut h);
    assert!(h.machine.memory().handles().is_global(next));
}
