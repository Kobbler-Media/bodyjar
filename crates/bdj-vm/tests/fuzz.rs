//! Mutated copies of the fixture classes fed through parsing, linking and execution. Every mutant
//! must succeed or end in a `VmError`, never a panic or an endless loop. The tests are slow and
//! ignored by default: `cargo test -p bdj-vm --test fuzz -- --ignored`.

mod common;

use std::collections::HashMap;
use std::sync::LazyLock;

use bdj_classfile::descriptor::Type;
use bdj_vm::{ClassLoader, JavaFault, Machine, MapClassLoader, Value, VmError};
use common::FIXTURES;

static UNMUTATED: LazyLock<HashMap<&str, Vec<u8>>> =
    LazyLock::new(|| FIXTURES.iter().map(|&(name, file)| (name, common::read_fixture(file))).collect());

/// Its own classes, then the unmutated fixtures: a class only loads with its supertypes.
struct AmongFixtures(MapClassLoader);

impl ClassLoader for AmongFixtures {
    fn find_class(&self, name: &str) -> Option<Vec<u8>> {
        self.0.find_class(name).or_else(|| UNMUTATED.get(name).cloned())
    }
}

fn feed(mutant: Vec<u8>, internal_name: &str) {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    // Both names answer with the mutant, so a corrupted superclass can lead back into the same
    // bytes.
    loader.insert(internal_name.to_string(), mutant.clone());
    loader.insert("any/Other".to_string(), mutant);
    // Probes that reach interface resolution, field access and thread start with the mutant.
    loader.insert("fuzz/IfaceProbe".to_string(), iface_probe_bytes());
    loader.insert("fuzz/ObjProbe".to_string(), obj_probe_bytes());
    loader.insert("fuzz/SpawnProbe".to_string(), spawn_probe_bytes());
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut machine = Machine::new(Box::new(AmongFixtures(loader)));
    bdj_corelib::install(&mut machine);
    // Tight limits, so mutants that loop or recurse end quickly.
    machine.set_step_budget(Some(50_000));
    machine.set_max_call_depth(16);

    let entry = match machine.load_class(internal_name) {
        Ok(e) => e,
        Err(e) => {
            assert!(
                matches!(e, VmError::Java(_) | VmError::Trap(_)),
                "load must yield a clean VmError, got {e:?}"
            );
            return;
        }
    };

    let cf = &entry.cf;
    let pool = cf.constant_pool();
    let names: Vec<(String, String)> = cf
        .methods()
        .iter()
        .map(|m| {
            (
                pool.utf8(m.name_index()).unwrap_or("<bad>").to_string(),
                pool.utf8(m.descriptor_index()).unwrap_or("()V").to_string(),
            )
        })
        .collect();
    for (name, desc) in &names {
        if name == "<init>" {
            continue;
        }
        let args = dummy_args(desc);
        let _ = machine.invoke_static(internal_name, name, desc, &args);
    }
    let _ = machine.invoke_static(internal_name, "<clinit>", "()V", &[]);

    // Load the mutant's supertypes so the probes walk hierarchies built from mutated bytes.
    for sup in entry.super_name.iter().chain(entry.interface_names.iter()) {
        let _ = machine.load_class(sup);
    }
    let _ = machine.invoke_static(internal_name, "probe$Undeclared", "()V", &[]);
    let _ = machine.load_class("any/Other");
    let _ = machine.invoke_static("any/Other", "probe$Undeclared", "()V", &[]);
    let _ = machine.invoke_static("fuzz/IfaceProbe", "run", "()V", &[]);
    for probe in [
        "probeNew",
        "probeInit",
        "probeGetF",
        "probePutF",
        "probeCast",
        "probeArr",
        "probeMna",
    ] {
        let _ = machine.invoke_static("fuzz/ObjProbe", probe, "()V", &[]);
    }
    // Start a thread with the mutant as its `Runnable`. The join is timed and the interrupt stops
    // a thread that is still sleeping or joining.
    if let Ok(Some(Value::Ref(t))) =
        machine.invoke_static("fuzz/SpawnProbe", "spawn", "()Ljava/lang/Thread;", &[])
    {
        if !t.is_null() {
            let _ = machine.call_method(t, "join", "(J)V", &[Value::Long(200)]);
            if let Ok(Value::Long(id)) = machine.call_method(t, "getId", "()J", &[]) {
                if let Some(rec) = machine.thread_table().get(bdj_vm::thread::ThreadId(id as u64)) {
                    rec.interrupt();
                }
            }
        }
    }
}

/// `run()V` calls a missing method on `any/Other` with `invokeinterface` on null, so the
/// interface hierarchy walk runs.
fn iface_probe_bytes() -> Vec<u8> {
    use common::Assembler;
    let mut a = Assembler::new();
    let this_idx = a.class("fuzz/IfaceProbe");
    let obj_idx = a.class("java/lang/Object");
    let target = a.class("any/Other");
    let nat = a.name_and_type("probe$Missing", "()V");
    let imr = a.interface_methodref(target, nat);
    let code: Vec<u8> = [
        0x01, // aconst_null
        0xb9, // invokeinterface
        (imr >> 8) as u8,
        (imr & 0xff) as u8,
        0x00, // count
        0x00, // reserved (v49+ rule)
        0xb1, // return
    ]
    .to_vec();
    let name_idx = a.utf8("run");
    let desc_idx = a.utf8("()V");
    let ms = vec![common::Method::java(0x0009, name_idx, desc_idx, 1, 0, code)];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

/// `spawn()` makes `any/Other` the target of a new `Thread`, starts it and returns it.
fn spawn_probe_bytes() -> Vec<u8> {
    use common::Assembler;
    let mut a = Assembler::new();
    let this_idx = a.class("fuzz/SpawnProbe");
    let obj_idx = a.class("java/lang/Object");
    let other_idx = a.class("any/Other");
    let oi = a.name_and_type("<init>", "()V");
    let o_init = a.methodref(other_idx, oi);
    let thread_idx = a.class("java/lang/Thread");
    let ti = a.name_and_type("<init>", "(Ljava/lang/Runnable;)V");
    let t_init = a.methodref(thread_idx, ti);
    let si = a.name_and_type("start", "()V");
    let start = a.methodref(thread_idx, si);
    let mut c: Vec<u8> = Vec::new();
    // new any/Other; dup; invokespecial <init>; astore_1
    c.push(0xbb);
    c.extend_from_slice(&other_idx.to_be_bytes());
    c.push(0x59); // dup
    c.push(0xb7); // invokespecial
    c.extend_from_slice(&o_init.to_be_bytes());
    c.push(0x4c); // astore_1
    // new Thread; dup; aload_1; invokespecial <init>(Runnable); astore_2
    c.push(0xbb);
    c.extend_from_slice(&thread_idx.to_be_bytes());
    c.push(0x59);
    c.push(0x2b); // aload_1
    c.push(0xb7);
    c.extend_from_slice(&t_init.to_be_bytes());
    c.push(0x4d); // astore_2
    // aload_2; invokevirtual start; aload_2; areturn
    c.push(0x2c); // aload_2
    c.push(0xb6);
    c.extend_from_slice(&start.to_be_bytes());
    c.push(0x2c);
    c.push(0xb0); // areturn
    let ms = vec![common::Method::java(
        0x0009,
        a.utf8("spawn"),
        a.utf8("()Ljava/lang/Thread;"),
        3,
        3,
        c,
    )];
    a.build(this_idx, Some(obj_idx), 0x0021, &[], &ms)
}

/// Static `()V` methods that allocate, access a field, cast and build arrays of `any/Other`.
/// As javac does, `anewarray` names the component class and `multianewarray` the array type.
fn obj_probe_bytes() -> Vec<u8> {
    use common::Assembler;
    let mut a = Assembler::new();
    let this_idx = a.class("fuzz/ObjProbe");
    let obj_idx = a.class("java/lang/Object");
    let other_idx = a.class("any/Other");
    let n_init = a.name_and_type("<init>", "()V");
    let mr_init = a.methodref(other_idx, n_init);
    let n_f = a.name_and_type("f", "I");
    let fr_f = a.fieldref(other_idx, n_f);
    // mna component: the full two-dimension descriptor form.
    let mna_comp = a.class("[[Lany/Other;");

    let probes: Vec<(&str, u16, Vec<u8>)> = vec![
        (
            "probeNew",
            1,
            {
                let mut c = vec![0xbb];
                c.extend_from_slice(&other_idx.to_be_bytes());
                c.extend_from_slice(&[0x57, 0xb1]); // pop, return
                c
            },
        ),
        (
            "probeInit",
            2,
            {
                let mut c = vec![0xbb];
                c.extend_from_slice(&other_idx.to_be_bytes());
                c.push(0x59); // dup
                c.push(0xb7); // invokespecial
                c.extend_from_slice(&mr_init.to_be_bytes());
                c.extend_from_slice(&[0x57, 0xb1]);
                c
            },
        ),
        (
            "probeGetF",
            2,
            {
                let mut c = vec![0xbb];
                c.extend_from_slice(&other_idx.to_be_bytes());
                c.push(0x59);
                c.push(0xb7);
                c.extend_from_slice(&mr_init.to_be_bytes());
                c.push(0xb4); // getfield
                c.extend_from_slice(&fr_f.to_be_bytes());
                c.extend_from_slice(&[0x57, 0xb1]);
                c
            },
        ),
        (
            "probePutF",
            2,
            {
                let mut c = vec![0xbb];
                c.extend_from_slice(&other_idx.to_be_bytes());
                c.push(0x59);
                c.push(0xb7);
                c.extend_from_slice(&mr_init.to_be_bytes());
                c.push(0x05); // iconst_2
                c.push(0xb5); // putfield
                c.extend_from_slice(&fr_f.to_be_bytes());
                c.push(0xb1);
                c
            },
        ),
        (
            "probeCast",
            2,
            {
                let mut c = vec![0xbb];
                c.extend_from_slice(&other_idx.to_be_bytes());
                c.push(0x59);
                c.push(0xc1); // instanceof (the stub Object, not the mutant)
                c.extend_from_slice(&obj_idx.to_be_bytes());
                c.push(0x57);
                c.push(0xc0); // checkcast
                c.extend_from_slice(&obj_idx.to_be_bytes());
                c.extend_from_slice(&[0x57, 0xb1]);
                c
            },
        ),
        (
            "probeArr",
            1,
            {
                let mut c = vec![0x05]; // iconst_2
                c.push(0xbd); // anewarray
                c.extend_from_slice(&other_idx.to_be_bytes());
                c.extend_from_slice(&[0x57, 0xb1]);
                c
            },
        ),
        (
            "probeMna",
            2,
            {
                let mut c = vec![0x05, 0x05]; // iconst_2, iconst_2
                c.push(0xc5); // multianewarray
                c.extend_from_slice(&mna_comp.to_be_bytes());
                c.push(0x02); // dims
                c.extend_from_slice(&[0x57, 0xb1]);
                c
            },
        ),
    ];
    let ms: Vec<common::Method> = probes
        .into_iter()
        .map(|(name, max_stack, code)| {
            let n = a.utf8(name);
            let d = a.utf8("()V");
            common::Method::java(0x0009, n, d, max_stack, 0, code)
        })
        .collect();
    a.build(this_idx, Some(obj_idx), 0x0021, &[], &ms)
}

/// Zero or null arguments for a descriptor, or none if it is malformed.
fn dummy_args(desc: &str) -> Vec<Value> {
    match bdj_classfile::MethodDescriptor::parse(desc) {
        Ok(bdj_classfile::descriptor::MemberDescriptor::Method(m)) => m
            .params()
            .iter()
            .map(|t| match t {
                Type::Long => Value::Long(0),
                Type::Float => Value::Float(0.0),
                Type::Double => Value::Double(0.0),
                _ => Value::Int(0),
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
#[ignore]
fn fuzz_single_bit_flips() {
    for (internal, file) in FIXTURES {
        let bytes = common::read_fixture(file);
        let mut positions: Vec<usize> = (0..64.min(bytes.len())).collect();
        positions.extend((0..bytes.len()).step_by(16));
        positions.sort_unstable();
        positions.dedup();
        for pos in positions {
            for bit in 0..8 {
                let mut m = bytes.clone();
                m[pos] ^= 1 << bit;
                feed(m, internal);
            }
        }
    }
}

#[test]
#[ignore]
fn fuzz_byte_replacements() {
    const EVIL: [u8; 6] = [0x00, 0xff, 0xc4, 0xaa, 0xab, 0xba];
    for (internal, file) in FIXTURES {
        let bytes = common::read_fixture(file);
        let mut pos = 0usize;
        let mut stride = 7;
        while pos < bytes.len() {
            for &evil in &EVIL {
                let mut m = bytes.clone();
                m[pos] = evil;
                feed(m, internal);
            }
            pos += stride;
            stride += 1;
        }
    }
}

#[test]
#[ignore]
fn fuzz_truncations() {
    for (internal, file) in FIXTURES {
        let bytes = common::read_fixture(file);
        for frac in [0usize, 1, 4, 8, 16, 64] {
            if frac < bytes.len() {
                feed(bytes[..frac].to_vec(), internal);
            }
        }
        feed(bytes[..bytes.len() / 2].to_vec(), internal);
    }
}

/// Flips every byte of a code array that uses `wide`, switches, branches and invokes; flips
/// across a whole file rarely land there.
#[test]
#[ignore]
fn fuzz_code_payload() {
    use common::Assembler;
    let code: Vec<u8> = [
        0x1a,                   // iload_0
        0x9a, 0x00, 0x05,       // ifne +6
        0x03, 0xac,             // iconst_0, ireturn
        0x1a, 0x04, 0x60,       // iload_0, iconst_1, iadd
        0xc4, 0x36, 0x01, 0x2c, // wide istore 300
        0xaa, 0x00, 0x00,       // tableswitch (padded)
        0x00, 0x00, 0x00, 0x02, // default
        0x00, 0x00, 0x00, 0x00, // low
        0x00, 0x00, 0x00, 0x00, // high
        0x00, 0x00, 0x00, 0x02, // t[0]
        0xab, 0x00, 0x00,       // lookupswitch (padded)
        0x00, 0x00, 0x00, 0x02, // default
        0x00, 0x00, 0x00, 0x01, // npairs
        0x00, 0x00, 0x00, 0x01, // k
        0x00, 0x00, 0x00, 0x02, // t
        0xc8, 0x00, 0x00, 0x00, 0xf0, // goto_w -16
        0xb8, 0x00, 0x00,       // invokestatic (filled below)
        0xac,                   // ireturn
    ]
    .to_vec();
    let mut a = Assembler::new();
    let this_idx = a.class("fuzz/Mut");
    let obj_idx = a.class("java/lang/Object");
    let nat = a.name_and_type("run", "(I)I");
    let mr = a.methodref(this_idx, nat);
    let mut code = code;
    let ipos = code.iter().position(|&b| b == 0xb8).expect("b8 present");
    code[ipos + 1] = (mr >> 8) as u8;
    code[ipos + 2] = (mr & 0xff) as u8;
    let name_idx = a.utf8("run");
    let desc_idx = a.utf8("(I)I");
    let ms = vec![common::Method::java(0x0009, name_idx, desc_idx, 4, 302, code.clone())];
    let base = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);

    feed(base.clone(), "fuzz/Mut");

    const EVIL: [u8; 10] = [0x00, 0xff, 0x10, 0x15, 0x36, 0x84, 0xaa, 0xab, 0xc4, 0xc8];
    for i in 0..code.len() {
        for &evil in &EVIL {
            if code[i] == evil {
                continue;
            }
            let mut code2 = code.clone();
            code2[i] = evil;
            let mut a2 = Assembler::new();
            let t2 = a2.class("fuzz/Mut");
            let o2 = a2.class("java/lang/Object");
            let n2 = a2.name_and_type("run", "(I)I");
            let mr2 = a2.methodref(t2, n2);
            if let Some(ip) = code2.iter().position(|&b| b == 0xb8) {
                code2[ip + 1] = (mr2 >> 8) as u8;
                code2[ip + 2] = (mr2 & 0xff) as u8;
            }
            let nm = a2.utf8("run");
            let ds = a2.utf8("(I)I");
            let ms2 = vec![common::Method::java(0x0009, nm, ds, 4, 302, code2)];
            let m = a2.build(t2, Some(o2), 0x0031, &[], &ms2);
            feed(m, "fuzz/Mut");
        }
    }
}

/// Flips every bit of each exception table row of `Try.class`, which the sparser whole-file
/// sweeps can miss.
#[test]
#[ignore]
fn fuzz_unwinder_hostile_tables() {
    let bytes = common::read_fixture("Try.class");
    let mut loader_machine = common::fixture_machine();
    let entry = loader_machine
        .load_class("exec/Try")
        .expect("exec/Try loads in the fixture world");
    let mut patterns: Vec<[u8; 8]> = Vec::new();
    for m in entry.methods.iter() {
        if let Some(code) = m.code.as_ref() {
            for row in code.exception_table.iter() {
                let mut p = [0u8; 8];
                p[0..2].copy_from_slice(&row.start_pc().to_be_bytes());
                p[2..4].copy_from_slice(&row.end_pc().to_be_bytes());
                p[4..6].copy_from_slice(&row.handler_pc().to_be_bytes());
                p[6..8].copy_from_slice(&row.catch_type().to_be_bytes());
                patterns.push(p);
            }
        }
    }
    assert!(
        !patterns.is_empty(),
        "Try.class must carry exception tables for this probe to mean anything"
    );
    let mut fed = 0usize;
    for p in &patterns {
        if let Some(off) = find_subslice(&bytes, p) {
            for i in 0..8 {
                for bit in 0..8 {
                    let mut m = bytes.clone();
                    m[off + i] ^= 1 << bit;
                    feed(m, "exec/Try");
                    fed += 1;
                }
            }
        }
    }
    assert!(fed > 0, "no exception-table row pattern located in Try.class");
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > hay.len() {
        return None;
    }
    (0..=(hay.len() - needle.len())).position(|i| &hay[i..i + needle.len()] == needle)
}

#[test]
#[ignore]
fn fuzz_control_unmutated_clean() {
    for (internal, _) in FIXTURES {
        if internal.starts_with("bench/") {
            continue; // Bench spins for throughput measurement
        }
        let mut loader = MapClassLoader::new();
        loader.insert("java/lang/Object", common::object_class_bytes());
        for (name, bytes) in bdj_corelib::classes() {
            loader.insert(name, bytes);
        }
        let mut machine = Machine::new(Box::new(AmongFixtures(loader)));
        machine.set_step_budget(Some(2_000_000));
        machine.set_max_call_depth(64);
        let entry = machine
            .load_class(internal)
            .unwrap_or_else(|e| panic!("{internal}: load {e}"));
        let _ = entry;
        let out = machine.invoke_static(internal, "<clinit>", "()V", &[]);
        assert!(
            !matches!(out, Err(VmError::Trap(_))),
            "{internal}: <clinit> trapped: {out:?}"
        );
    }

    let mut a = common::Assembler::new();
    let this_idx = a.class("fuzz/Div0");
    let obj_idx = a.class("java/lang/Object");
    let code: Vec<u8> = [0x04, 0x03, 0x6c, 0xac].to_vec(); // 1 / 0, ireturn
    let name_idx = a.utf8("run");
    let desc_idx = a.utf8("()I");
    let ms = vec![common::Method::java(0x0009, name_idx, desc_idx, 2, 0, code)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert("fuzz/Div0", bytes);
    let mut machine = Machine::new(Box::new(loader));
    let err = machine
        .invoke_static("fuzz/Div0", "run", "()I", &[])
        .expect_err("must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::ArithmeticByZero)),
        "{err:?}"
    );
}
fn machine_with(entries: Vec<(String, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, bytes) in entries {
        loader.insert(name, bytes);
    }
    let mut machine = Machine::new(Box::new(loader));
    machine.set_step_budget(Some(50_000));
    machine.set_max_call_depth(16);
    machine
}

fn init_method(a: &mut common::Assembler) -> common::Method {
    common::Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), 0, 1, vec![0xb1])
}

/// Hostile object shapes, each with the specific outcome it must have.
#[test]
#[ignore]
fn fuzz_object_model() {
    use common::Assembler;

    // A. The field is declared `I` but read as `J`. JVMS 5.4.3.2 matches name and descriptor, so
    // NoSuchFieldError.
    {
        let mut a = Assembler::new();
        let this_idx = a.class("fuzz/LieFld");
        let obj_idx = a.class("java/lang/Object");
        let field = common::Field {
            access: 0x0001,
            name_idx: a.utf8("f"),
            desc_idx: a.utf8("I"),
        };
        let n_init = a.name_and_type("<init>", "()V");
        let mr_init = a.methodref(this_idx, n_init);
        let n_lie = a.name_and_type("f", "J");
        let fr_lie = a.fieldref(this_idx, n_lie);
        // read()V { new LieFld; dup; invokespecial <init>; lconst_0;
        //           getfield f:J; pop; return }
        let mut code = vec![0xbb];
        code.extend_from_slice(&this_idx.to_be_bytes());
        code.push(0x59); // dup
        code.push(0xb7); // invokespecial
        code.extend_from_slice(&mr_init.to_be_bytes());
        code.push(0x09); // lconst_0
        code.push(0xb4); // getfield
        code.extend_from_slice(&fr_lie.to_be_bytes());
        code.extend_from_slice(&[0x57, 0xb1]); // pop, return
        let init = init_method(&mut a);
        let read = common::Method::java(0x0009, a.utf8("read"), a.utf8("()V"), 2, 1, code);
        let bytes = a.build(this_idx, Some(obj_idx), 0x0021, &[field], &[init, read]);
        let mut m = machine_with(vec![("fuzz/LieFld".to_string(), bytes)]);
        let err = m
            .invoke_static("fuzz/LieFld", "read", "()V", &[])
            .expect_err("a lying field descriptor must fault");
        assert!(
            matches!(err, VmError::Java(JavaFault::NoSuchFieldError { .. })),
            "{err:?}"
        );
    }

    // B. A fieldref into a missing class (NoClassDefFoundError) and into a class without the field
    // (NoSuchFieldError). Resolution comes before the null check.
    {
        let mut a = Assembler::new();
        let this_idx = a.class("fuzz/WrongOwner");
        let obj_idx = a.class("java/lang/Object");
        let ghost_idx = a.class("fuzz/Ghost");
        let n_g = a.name_and_type("f", "I");
        let fr_ghost = a.fieldref(ghost_idx, n_g);
        let n_n = a.name_and_type("nope", "I");
        let fr_nope = a.fieldref(obj_idx, n_n);
        let mut ghost_code = vec![0x01]; // aconst_null
        ghost_code.push(0xb4);
        ghost_code.extend_from_slice(&fr_ghost.to_be_bytes());
        ghost_code.extend_from_slice(&[0x57, 0xb1]);
        let mut nope_code = vec![0x01];
        nope_code.push(0xb4);
        nope_code.extend_from_slice(&fr_nope.to_be_bytes());
        nope_code.extend_from_slice(&[0x57, 0xb1]);
        let ghost =
            common::Method::java(0x0009, a.utf8("ghost"), a.utf8("()V"), 1, 1, ghost_code);
        let nope = common::Method::java(0x0009, a.utf8("nofield"), a.utf8("()V"), 1, 1, nope_code);
        let bytes = a.build(this_idx, Some(obj_idx), 0x0021, &[], &[ghost, nope]);
        let mut m = machine_with(vec![("fuzz/WrongOwner".to_string(), bytes)]);
        let e1 = m
            .invoke_static("fuzz/WrongOwner", "ghost", "()V", &[])
            .expect_err("a missing owner class must fault");
        assert!(
            matches!(e1, VmError::Java(JavaFault::NoClassDefFoundError { .. })),
            "{e1:?}"
        );
        let e2 = m
            .invoke_static("fuzz/WrongOwner", "nofield", "()V", &[])
            .expect_err("an absent field must fault");
        assert!(
            matches!(e2, VmError::Java(JavaFault::NoSuchFieldError { .. })),
            "{e2:?}"
        );
    }

    // C. A field inherited through 40 levels.
    {
        let depth = 40usize;
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        for i in 0..depth {
            let mut a = Assembler::new();
            let this_idx = a.class(&format!("fuzz/Deep{i}"));
            let sup_idx = if i == 0 {
                a.class("java/lang/Object")
            } else {
                a.class(&format!("fuzz/Deep{}", i - 1))
            };
            let field = common::Field {
                access: 0x0001,
                name_idx: a.utf8(&format!("f{i}")),
                desc_idx: a.utf8("I"),
            };
            let mut methods = Vec::new();
            if i == depth - 1 {
                // probe()I { new Deep39; dup; bipush 42; putfield Deep0.f0 I; getfield Deep0.f0 I;
                // ireturn }
                let deep0_idx = a.class("fuzz/Deep0");
                let n_f0 = a.name_and_type("f0", "I");
                let fr0 = a.fieldref(deep0_idx, n_f0);
                let mut code = vec![0xbb];
                code.extend_from_slice(&this_idx.to_be_bytes());
                code.push(0x59); // dup
                code.push(0x10); // bipush
                code.push(42);
                code.push(0xb5); // putfield
                code.extend_from_slice(&fr0.to_be_bytes());
                code.push(0xb4); // getfield
                code.extend_from_slice(&fr0.to_be_bytes());
                code.push(0xac); // ireturn
                let init = init_method(&mut a);
                let probe =
                    common::Method::java(0x0009, a.utf8("probe"), a.utf8("()I"), 3, 1, code);
                methods.push(init);
                methods.push(probe);
            }
            let bytes = a.build(this_idx, Some(sup_idx), 0x0021, &[field], &methods);
            entries.push((format!("fuzz/Deep{i}"), bytes));
        }
        let mut m = machine_with(entries);
        let out = m
            .invoke_static("fuzz/Deep39", "probe", "()I", &[])
            .expect("a 40-level chain must run");
        assert!(matches!(out, Some(Value::Int(42))), "{out:?}");
    }

    // Past `CLASS_DEPTH_CAP` (256) the class walk must fault, not overflow the native stack.
    {
        let depth = 300usize;
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        for i in 0..depth {
            let mut a = Assembler::new();
            let this_idx = a.class(&format!("fuzz/Tall{i}"));
            let sup_idx = if i == 0 {
                a.class("java/lang/Object")
            } else {
                a.class(&format!("fuzz/Tall{}", i - 1))
            };
            let mut methods = Vec::new();
            if i == depth - 1 {
                let touch =
                    common::Method::java(0x0009, a.utf8("touch"), a.utf8("()V"), 0, 0, vec![0xb1]);
                methods.push(touch);
            }
            let bytes = a.build(this_idx, Some(sup_idx), 0x0021, &[], &methods);
            entries.push((format!("fuzz/Tall{i}"), bytes));
        }
        let mut m = machine_with(entries);
        let err = m
            .invoke_static("fuzz/Tall299", "touch", "()V", &[])
            .expect_err("a 300-level chain exceeds the depth cap");
        assert!(
            matches!(err, VmError::Java(JavaFault::StackOverflowError)),
            "{err:?}"
        );
    }

    // D. A field whose type is its own class: every field is one slot, so nothing expands.
    {
        let mut a = Assembler::new();
        let this_idx = a.class("fuzz/Cyc");
        let obj_idx = a.class("java/lang/Object");
        let f_self = common::Field {
            access: 0x0001,
            name_idx: a.utf8("self"),
            desc_idx: a.utf8("Lfuzz/Cyc;"),
        };
        let f_others = common::Field {
            access: 0x0001,
            name_idx: a.utf8("others"),
            desc_idx: a.utf8("[Lfuzz/Cyc;"),
        };
        let n_init = a.name_and_type("<init>", "()V");
        let mr_init = a.methodref(this_idx, n_init);
        let n_self = a.name_and_type("self", "Lfuzz/Cyc;");
        let fr_self = a.fieldref(this_idx, n_self);
        let n_others = a.name_and_type("others", "[Lfuzz/Cyc;");
        let fr_others = a.fieldref(this_idx, n_others);
        // read()V { new Cyc; dup; invokespecial <init>;
        //           dup; getfield self; pop;
        //           dup; getfield others; pop; pop; return }
        let mut code = vec![0xbb];
        code.extend_from_slice(&this_idx.to_be_bytes());
        code.push(0x59);
        code.push(0xb7);
        code.extend_from_slice(&mr_init.to_be_bytes());
        code.push(0x59); // dup the receiver for each field read
        code.push(0xb4);
        code.extend_from_slice(&fr_self.to_be_bytes());
        code.push(0x57);
        code.push(0x59);
        code.push(0xb4);
        code.extend_from_slice(&fr_others.to_be_bytes());
        code.extend_from_slice(&[0x57, 0x57, 0xb1]);
        let init = init_method(&mut a);
        let read = common::Method::java(0x0009, a.utf8("read"), a.utf8("()V"), 2, 1, code);
        let bytes = a.build(this_idx, Some(obj_idx), 0x0021, &[f_self, f_others], &[init, read]);
        let mut m = machine_with(vec![("fuzz/Cyc".to_string(), bytes)]);
        m.invoke_static("fuzz/Cyc", "read", "()V", &[])
            .expect("self-referential field types must stay clean");
    }

    // Two classes that extend each other.
    {
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        for (name, sup) in [("fuzz/CycA", "fuzz/CycB"), ("fuzz/CycB", "fuzz/CycA")] {
            let mut a = Assembler::new();
            let this_idx = a.class(name);
            let sup_idx = a.class(sup);
            // touch()V { new <name>; pop; return }
            let mut code = vec![0xbb];
            code.extend_from_slice(&this_idx.to_be_bytes());
            code.extend_from_slice(&[0x57, 0xb1]);
            let touch = common::Method::java(0x0009, a.utf8("touch"), a.utf8("()V"), 1, 0, code);
            let bytes = a.build(this_idx, Some(sup_idx), 0x0021, &[], &[touch]);
            entries.push((name.to_string(), bytes));
        }
        let mut m = machine_with(entries);
        let cycle = m.invoke_static("fuzz/CycA", "touch", "()V", &[]);
        assert!(matches!(cycle, Err(VmError::Java(JavaFault::ClassCircularityError { .. }))), "{cycle:?}");
    }
}
