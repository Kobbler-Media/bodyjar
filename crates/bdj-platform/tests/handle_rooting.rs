//! A handle that only Rust code holds is not a GC root: a collection frees the object and the
//! handle goes stale. `Session::retain` and `Machine::promote_global` root it without changing the
//! handle.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use bdj_corelib::emitter::{ClassBuilder, ACCESS_PUBLIC, ACCESS_STATIC};
use bdj_platform::codegen::Body;
use bdj_platform::harness::Harness;
use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Value};

/// `rooting/Junk` has a field `ref` and a static `burn(n)`, which allocates `n` instances to force a
/// collection.
fn junk_class() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PUBLIC, "ref", "Ljava/lang/Object;");
    let obj_init = b.methodref("java/lang/Object", "<init>", "()V");
    let mut init = Body::new();
    init.aload_0().invokespecial(obj_init).ret();
    b.method_with_code(ACCESS_PUBLIC, "<init>", "()V", init.build(1, 1));

    let self_class = b.class("rooting/Junk");
    let self_init = b.methodref("rooting/Junk", "<init>", "()V");
    let mut burn = Body::new();
    burn.iconst_0().istore_1();
    burn.label("loop");
    burn.op_new(self_class).dup().invokespecial(self_init).pop();
    burn.op(0x84).u8(1).u8(1); // iinc 1, 1
    burn.iload_1().iload_0().if_icmplt("loop");
    burn.ret();
    b.method_with_code(
        ACCESS_PUBLIC | ACCESS_STATIC,
        "burn",
        "(I)V",
        burn.build(2, 2),
    );

    b.build("rooting/Junk", Some("java/lang/Object"), ACCESS_PUBLIC)
}

#[test]
fn rust_held_handle_goes_stale_and_globalised_survives() {
    let mut h = Harness::new(vec![("rooting/Junk", junk_class())]);

    let entry = h
        .machine
        .load_class("rooting/Junk")
        .expect("the fixture class loads");
    let layout = h
        .machine
        .instance_layout(&entry)
        .expect("the layout builds");
    let alloc = |m: &mut bdj_vm::Machine| {
        let mut made = JRef::NULL;
        m.local_frame(|m| made = m.alloc_instance_obj(&entry, &layout).expect("the instance allocates"));
        made
    };

    // Held only by a Rust map.
    let mut rust_table: HashMap<u32, Vec<JRef>> = HashMap::new();
    let plain = alloc(&mut h.machine);
    rust_table.entry(1).or_default().push(plain);

    let retained = alloc(&mut h.machine);
    let retained_addr = h.machine.obj_addr(retained).expect("retained resolves");
    let retained = h.session.retain(&mut h.machine, retained);

    let owner = alloc(&mut h.machine);
    let listed = alloc(&mut h.machine);
    h.session.add_listener(&mut h.machine, owner, listed);

    h.machine
        .invoke_static("rooting/Junk", "burn", "(I)V", &[Value::Int(400_000)])
        .expect("burn runs");

    let plain_res = h.machine.runtime_type_name(rust_table[&1][0]);
    let retained_res = h.machine.runtime_type_name(retained);
    let stored = h.session.listeners(&h.machine, owner);
    assert_eq!(
        stored,
        vec![listed],
        "add_listener stores the ORIGINAL handle (JRef identity is untouched by retain)"
    );
    let listed_res = h.machine.runtime_type_name(stored[0]);

    println!("plain  (Rust-table only): {plain_res:?}");
    println!("retained (session-held)  : {retained_res:?}");
    println!("listed   (add_listener)  : {listed_res:?}");
    let snap = h.machine.memory().snapshot();
    println!(
        "heap: gc_count={} live_objects={}",
        snap.gc_count, snap.live_objects
    );

    // Without a collection the checks below prove nothing.
    assert!(
        snap.gc_count > 0,
        "the pressure never collected (gc_count = 0)"
    );

    match &plain_res {
        Err(JavaFault::IncompatibleClassChangeError { what }) => assert!(
            what.contains("stale handle (generation mismatch)"),
            "the stale fault text drifted: {what:?}"
        ),
        other => panic!("the Rust-table-only handle must go stale, got {other:?}"),
    }
    assert!(h.machine.obj_addr(plain).is_err());

    assert_eq!(
        retained_res.as_deref(),
        Ok("rooting/Junk"),
        "the retained handle must survive the collect"
    );
    assert_eq!(
        h.machine.obj_addr(retained).ok(),
        Some(retained_addr),
        "retain must not change what the handle addresses"
    );

    assert_eq!(listed_res.as_deref(), Ok("rooting/Junk"));
    assert_ne!(
        h.machine.obj_addr(plain).ok(),
        h.machine.obj_addr(listed).ok(),
        "the stale handle must not have aliased a recycled slot here"
    );
}

/// Promotion must not create a second handle. Fields store addresses, and reading one looks the
/// handle up by address, so a second handle would come back from the field instead of the first.
#[test]
fn promote_global_preserves_identity_and_roots_the_object() {
    let mut h = Harness::new(vec![("rooting/Junk", junk_class())]);
    let entry = h
        .machine
        .load_class("rooting/Junk")
        .expect("the fixture class loads");
    let layout = h
        .machine
        .instance_layout(&entry)
        .expect("the layout builds");

    let obj = h
        .machine
        .alloc_instance_obj(&entry, &layout)
        .expect("the instance allocates");
    let holder = h
        .machine
        .alloc_instance_obj(&entry, &layout)
        .expect("the holder allocates");

    let bits_before = obj.0;
    let gen_before = obj.gen();
    let index_before = obj.index();
    let addr = h.machine.obj_addr(obj).expect("obj resolves");
    assert_eq!(
        h.machine
            .memory()
            .handle_for_addr(addr)
            .expect("the reverse index holds obj"),
        obj,
        "pre-condition: obj's canonical handle IS obj"
    );

    let slot = layout
        .slot_of("ref", "Ljava/lang/Object;", "rooting/Junk")
        .expect("the fixture declares the ref field");
    h.machine
        .field_set(holder, layout.offsets[slot], "Ljava/lang/Object;", Value::Ref(obj))
        .expect("field_set");
    let round_trip = h
        .machine
        .field_get(holder, layout.offsets[slot], "Ljava/lang/Object;")
        .expect("field_get");
    assert_eq!(
        round_trip,
        Value::Ref(obj),
        "pre-condition: the field round-trip reproduces obj's handle"
    );

    let promoted = h
        .machine
        .promote_global(obj)
        .expect("promote_global succeeds on a live handle");
    assert_eq!(promoted, obj, "promote returns the SAME handle");
    assert_eq!(promoted.0, bits_before, "handle BITS unchanged");
    assert_eq!(promoted.gen(), gen_before, "generation unchanged");
    assert_eq!(promoted.index(), index_before, "slot index unchanged");
    assert_eq!(
        h.machine.obj_addr(promoted).expect("promoted resolves"),
        addr,
        "address unchanged"
    );
    assert!(
        h.machine.memory().handles().is_global(obj),
        "the slot now carries FLAG_GLOBAL"
    );
    assert_eq!(
        h.machine
            .memory()
            .handle_for_addr(addr)
            .expect("the reverse index still holds the address"),
        obj,
        "reverse index unchanged — promote minted NO twin"
    );

    let round_trip_after = h
        .machine
        .field_get(holder, layout.offsets[slot], "Ljava/lang/Object;")
        .expect("field_get after promote");
    assert_eq!(
        round_trip_after,
        Value::Ref(obj),
        "the field round-trip must still reproduce obj's handle after promote"
    );

    // The holder is only a Rust local, so it needs rooting too.
    h.machine
        .promote_global(holder)
        .expect("the holder promotes too");
    h.machine
        .invoke_static("rooting/Junk", "burn", "(I)V", &[Value::Int(400_000)])
        .expect("burn runs");
    let snap = h.machine.memory().snapshot();
    assert!(snap.gc_count > 0, "the pressure never collected");
    assert_eq!(
        h.machine.runtime_type_name(obj).as_deref(),
        Ok("rooting/Junk"),
        "the promoted object survived the collect"
    );
    assert_eq!(
        h.machine.obj_addr(obj).expect("obj still resolves"),
        addr,
        "the address is unchanged across the collect"
    );
    let round_trip_collect = h
        .machine
        .field_get(holder, layout.offsets[slot], "Ljava/lang/Object;")
        .expect("field_get after collect");
    assert_eq!(
        round_trip_collect,
        Value::Ref(obj),
        "identity holds across the collect too"
    );
}