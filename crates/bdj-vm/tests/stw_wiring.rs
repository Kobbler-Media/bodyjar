//! Collections under real heap pressure while a frame local holds the only reference.

mod common;

use bdj_vm::{Machine, MapClassLoader, Value};
use common::{Assembler, Method};

const PUB_STATIC: u16 = 0x0001 | 0x0008;
const PUB_NATIVE: u16 = 0x0001 | 0x0008 | 0x0100;

fn machine_with(classes: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, bytes) in classes {
        loader.insert(name, bytes);
    }
    Machine::new(Box::new(loader))
}

/// `run()I` gets a string from `fill`, which also leaves garbage past the collection trigger, keeps
/// it in local 0 across a nop sled longer than `GC_POLL_INTERVAL`, then calls a method on it in
/// `check`.
#[test]
fn frame_root_survives_boundary_collection_under_pressure() {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let str_idx = a.class("java/lang/String");
    let p_idx = a.class("probe/P");
    let main_idx = a.class("probe/Main");

    let fill_name = a.utf8("fill");
    let fill_desc = a.utf8("()Ljava/lang/String;");
    let check_name = a.utf8("check");
    let check_desc = a.utf8("(Ljava/lang/String;)I");
    let int_desc = a.utf8("()I");
    let p_bytes = a.build(
        p_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[
            Method::native(PUB_NATIVE, fill_name, fill_desc),
            Method::native(PUB_NATIVE, check_name, check_desc),
        ],
    );

    let ping_name = a.utf8("ping");
    let ping_code = vec![0x03, 0xac];
    let str_ms = vec![Method::java(0x0001, ping_name, int_desc, 1, 1, ping_code)];
    let str_bytes = a.build(str_idx, Some(obj_idx), 0x0031, &[], &str_ms);

    // probe/Main.run()I:
    //   pc0:    invokestatic probe/P.fill ()Ljava/lang/String;
    //   pc3:    astore_0
    //   pc4:    nop x 3000
    //   pc3004: aload_0
    //   pc3005: invokestatic probe/P.check (Ljava/lang/String;)I
    //   pc3008: ireturn
    let fill_ref = {
        let nat = a.name_and_type("fill", "()Ljava/lang/String;");
        a.methodref(p_idx, nat)
    };
    let check_ref = {
        let nat = a.name_and_type("check", "(Ljava/lang/String;)I");
        a.methodref(p_idx, nat)
    };
    let run_name = a.utf8("run");
    let run_desc = a.utf8("()I");
    let mut run_code = vec![
        0xb8,
        (fill_ref >> 8) as u8,
        (fill_ref & 0xff) as u8, // invokestatic fill
        0x4b, // astore_0
    ];
    run_code.extend(std::iter::repeat_n(0x00, 3000)); // the nop sled
    run_code.extend_from_slice(&[
        0x2a, // aload_0
        0xb8,
        (check_ref >> 8) as u8,
        (check_ref & 0xff) as u8, // invokestatic check
        0xac, // ireturn
    ]);
    let main_ms = vec![Method::java(PUB_STATIC, run_name, run_desc, 1, 2, run_code)];
    let main_bytes = a.build(main_idx, Some(obj_idx), 0x0031, &[], &main_ms);

    let mut m = machine_with(vec![
        ("java/lang/String", str_bytes),
        ("probe/P", p_bytes),
        ("probe/Main", main_bytes),
    ]);

    m.register_native("probe/P", "fill", "()Ljava/lang/String;", |_args, ctx| {
        // About 3 MiB of garbage.
        let big = "x".repeat(512);
        for _ in 0..3000 {
            let _ = ctx.new_string(&big)?;
        }
        ctx.new_string("victim").map(|r| Some(Value::Ref(r)))
    });

    m.register_native(
        "probe/P",
        "check",
        "(Ljava/lang/String;)I",
        |args, ctx| {
            let recv = match &args[0] {
                Value::Ref(r) => *r,
                other => panic!("check called with a non-ref argument: {other:?}"),
            };
            let zero = ctx.call_method(recv, "ping", "()I", &[])?;
            assert_eq!(zero, Value::Int(0), "ping on the frame-rooted victim");
            Ok(Some(Value::Int(0)))
        },
    );

    let out = m
        .invoke_static("probe/Main", "run", "()I", &[])
        .expect("run survives the boundary collections");
    assert_eq!(out, Some(Value::Int(0)), "check returned 0");
}