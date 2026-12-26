//! Call sites that resolved once keep selecting by receiver and passing arguments in
//! order.

mod common;

use bdj_vm::{Machine, MapClassLoader, Value};
use common::{Assembler, Method};

fn u2v(op: u8, v: u16) -> Vec<u8> {
    vec![op, (v >> 8) as u8, (v & 0xff) as u8]
}

fn int_machine(entries: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    for (name, bytes) in entries {
        loader.insert(name, bytes);
    }
    Machine::new(Box::new(loader))
}

/// One `invokevirtual` site with two receiver classes must follow the receiver, also when warm.
#[test]
fn monomorphic_slot_switches_with_receiver() {
    let mut ab = Assembler::new();
    let base_cls = ab.class("t/ICBase");
    let n_init = ab.utf8("<init>");
    let d_init = ab.utf8("()V");
    let n_m = ab.utf8("m");
    let d_m = ab.utf8("()I");
    let base = ab.build(
        base_cls,
        None,
        0x0001,
        &[],
        &[
            Method::java(0x0001, n_init, d_init, 1, 1, vec![0x2a, 0xb1]),
            Method::java(0x0001, n_m, d_m, 1, 1, vec![0x04, 0xac]),
        ],
    );

    let mut asb = Assembler::new();
    let sub_cls = asb.class("t/ICSub");
    let sub_base = asb.class("t/ICBase");
    let n_init = asb.utf8("<init>");
    let d_init = asb.utf8("()V");
    let n_m = asb.utf8("m");
    let d_m = asb.utf8("()I");
    let nat_init = asb.name_and_type("<init>", "()V");
    let mref_base_init = asb.methodref(sub_base, nat_init);
    let mut sub_init_body = vec![0x2a];
    sub_init_body.extend_from_slice(&u2v(0xb7, mref_base_init));
    sub_init_body.push(0xb1);
    let sub = asb.build(
        sub_cls,
        Some(sub_base),
        0x0021,
        &[],
        &[
            Method::java(0x0001, n_init, d_init, 1, 1, sub_init_body),
            Method::java(0x0001, n_m, d_m, 1, 1, vec![0x05, 0xac]),
        ],
    );

    // t/ICaller {
    //   static pick(t/ICBase)I { return arg.m(); }          // the one call site
    //   static run()I { pick(new Base) + pick(new Sub) }    // 1 + 2 = 3
    // }
    let mut ac = Assembler::new();
    let caller_cls = ac.class("t/ICaller");
    let c_base = ac.class("t/ICBase");
    let c_sub = ac.class("t/ICSub");
    let n_pick = ac.utf8("pick");
    let d_pick = ac.utf8("(Lt/ICBase;)I");
    let n_run = ac.utf8("run");
    let d_run = ac.utf8("()I");

    let nat_init = ac.name_and_type("<init>", "()V");
    let nat_m = ac.name_and_type("m", "()I");
    let nat_pick = ac.name_and_type("pick", "(Lt/ICBase;)I");
    let mref_pick = ac.methodref(caller_cls, nat_pick);
    let mref_base_init = ac.methodref(c_base, nat_init);
    let mref_sub_init = ac.methodref(c_sub, nat_init);
    let mref_base_m = ac.methodref(c_base, nat_m);

    let mut pick_body = vec![0x2a];
    pick_body.extend_from_slice(&u2v(0xb6, mref_base_m));
    pick_body.push(0xac);

    let mut run_body: Vec<u8> = Vec::new();
    run_body.extend_from_slice(&u2v(0xbb, c_base)); // new Base (a CLASS index)
    run_body.push(0x59); // dup
    run_body.extend_from_slice(&u2v(0xb7, mref_base_init)); // <init>
    run_body.extend_from_slice(&u2v(0xb8, mref_pick)); // pick(...)
    run_body.push(0x3b); // istore_0
    run_body.extend_from_slice(&u2v(0xbb, c_sub)); // new Sub
    run_body.push(0x59);
    run_body.extend_from_slice(&u2v(0xb7, mref_sub_init));
    run_body.extend_from_slice(&u2v(0xb8, mref_pick)); // the same site, Sub receiver
    run_body.push(0x3c); // istore_1
    run_body.push(0x1a); // iload_0
    run_body.push(0x1b); // iload_1
    run_body.push(0x60); // iadd
    run_body.push(0xac); // ireturn

    let caller = ac.build(
        caller_cls,
        None,
        0x0001,
        &[],
        &[
            Method::java(0x0009, n_pick, d_pick, 1, 1, pick_body),
            Method::java(0x0009, n_run, d_run, 2, 2, run_body),
        ],
    );

    let mut m = int_machine(vec![
        ("t/ICBase", base),
        ("t/ICSub", sub),
        ("t/ICaller", caller),
    ]);

    assert_eq!(
        m.invoke_static("t/ICaller", "run", "()I", &[])
            .expect("run() executes"),
        Some(Value::Int(3)),
        "the monomorphic slot must dispatch per receiver class"
    );
    assert_eq!(
        m.invoke_static("t/ICaller", "run", "()I", &[])
            .expect("run() executes (warm)"),
        Some(Value::Int(3)),
        "the cached path must re-dispatch per receiver class"
    );
}

/// Cached static calls with three ints and a long must keep the argument order.
#[test]
fn cached_invoke_preserves_argument_order() {
    // t/IMix {
    //   static mix(III)I  { return a + 10*b + 100*c }
    //   static mixL(IJ)J  { return a + b * 1000L }
    // }
    let mut am = Assembler::new();
    let mix_cls = am.class("t/IMix");
    let n_mix = am.utf8("mix");
    let d_mix = am.utf8("(III)I");
    let n_mixl = am.utf8("mixL");
    let d_mixl = am.utf8("(IJ)J");
    let c1000 = am.long(1000);

    // mix: a + 10*b + 100*c   (slots a=0, b=1, c=2)
    let mix_body: Vec<u8> = vec![
        0x1b, // iload_1
        0x10, 0x0a, // bipush 10
        0x68, // imul
        0x1a, // iload_0
        0x60, // iadd
        0x1c, // iload_2
        0x10, 0x64, // bipush 100
        0x68, // imul
        0x60, // iadd
        0xac, // ireturn
    ];
    let mixl_body: Vec<u8> = {
        let mut v = vec![0x1f]; // lload_1
        v.extend_from_slice(&[0x14, (c1000 >> 8) as u8, (c1000 & 0xff) as u8]); // ldc2_w 1000L
        v.extend_from_slice(&[
            0x69, // lmul
            0x1a, // iload_0
            0x85, // i2l
            0x61, // ladd
            0xad, // lreturn
        ]);
        v
    };
    let mix = am.build(
        mix_cls,
        None,
        0x0001,
        &[],
        &[
            Method::java(0x0009, n_mix, d_mix, 3, 3, mix_body),
            Method::java(0x0009, n_mixl, d_mixl, 3, 3, mixl_body),
        ],
    );

    // t/ICall3 {
    //   static go()J {
    //     mix(1,2,3) + mix(4,5,6) + mix(7,8,9)   (ints: 321+654+987 = 1962)
    //       + mixL(7, 123456L)                    (123456007)
    //   }                                          = 123457969
    // }
    let mut ac = Assembler::new();
    let call3_cls = ac.class("t/ICall3");
    let imix_cls = ac.class("t/IMix");
    let n_go = ac.utf8("go");
    let d_go = ac.utf8("()J");

    let nat_mixl = ac.name_and_type("mixL", "(IJ)J");
    let nat_mix = ac.name_and_type("mix", "(III)I");
    let mref_mix = ac.methodref(imix_cls, nat_mix);
    let mref_mixl = ac.methodref(imix_cls, nat_mixl);
    let c123456 = ac.long(123456);

    let mut go: Vec<u8> = Vec::new();
    // mix(1, 2, 3) = 2*10 + 1 + 3*100 = 321
    go.push(0x04);
    go.push(0x05);
    go.push(0x06);
    go.extend_from_slice(&u2v(0xb8, mref_mix));
    go.push(0x3b); // istore_0
    // mix(4, 5, 6) = 5*10 + 4 + 6*100 = 654
    go.push(0x07);
    go.push(0x08);
    go.push(0x10);
    go.push(0x06);
    go.extend_from_slice(&u2v(0xb8, mref_mix));
    go.push(0x3c); // istore_1
    // mix(7, 8, 9) = 8*10 + 7 + 9*100 = 987
    go.push(0x10);
    go.push(0x07);
    go.push(0x10);
    go.push(0x08);
    go.push(0x10);
    go.push(0x09);
    go.extend_from_slice(&u2v(0xb8, mref_mix));
    go.push(0x3d); // istore_2
    // mixL(7, 123456L) -> 123456007
    go.push(0x10);
    go.push(0x07);
    go.extend_from_slice(&u2v(0x14, c123456)); // ldc2_w
    go.extend_from_slice(&u2v(0xb8, mref_mixl));
    go.push(0x42); // lstore_3 (slots 3..4)
    go.push(0x1a); // iload_0
    go.push(0x1b); // iload_1
    go.push(0x60); // iadd
    go.push(0x1c); // iload_2
    go.push(0x60); // iadd
    go.push(0x85); // i2l
    go.push(0x21); // lload_3
    go.push(0x61); // ladd
    go.push(0xad); // lreturn

    let call3 = ac.build(
        call3_cls,
        None,
        0x0001,
        &[],
        &[Method::java(0x0009, n_go, d_go, 3, 5, go)],
    );

    let mut m = int_machine(vec![("t/IMix", mix), ("t/ICall3", call3)]);

    assert_eq!(
        m.invoke_static("t/ICall3", "go", "()J", &[])
            .expect("go() executes"),
        Some(Value::Long(123_457_969)),
        "mixed-kind argument marshalling must preserve order"
    );
    assert_eq!(
        m.invoke_static("t/ICall3", "go", "()J", &[])
            .expect("go() executes (warm)"),
        Some(Value::Long(123_457_969)),
        "the cached path must marshal identically"
    );
}