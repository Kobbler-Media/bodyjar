//! Natives naming fields, methods and classes: answers are cached per thread, and
//! must follow the class (not its name) and every redefinition.

mod common;

use bdj_vm::lookup::FieldName;
use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, Machine, MapClassLoader, Value};
use common::{u1, Assembler, Field, Method};

const NUMBER: FieldName = FieldName { name: "n", descriptor: "I", owner: "t/J" };

/// `class t/J { long pad[pads]; int n; int id() { return id; } }`
fn shape(pads: usize, id: u8) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("t/J");
    let object = a.class("java/lang/Object");
    let mut fields: Vec<Field> = (0..pads)
        .map(|i| Field { access: 1, name_idx: a.utf8(&format!("pad{i}")), desc_idx: a.utf8("J") })
        .collect();
    fields.push(Field { access: 1, name_idx: a.utf8("n"), desc_idx: a.utf8("I") });
    let code = [u1(0x10, id), vec![0xac]].concat();
    let method = Method::java(1, a.utf8("id"), a.utf8("()I"), 1, 1, code);
    a.build(this, Some(object), 0x0021, &fields, &[method])
}

fn machine() -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    Machine::new(Box::new(loader))
}

fn instance(m: &mut Machine, scope: ScopeId) -> JRef {
    let class = m.load_class_in(scope, "t/J").unwrap();
    let layout = m.instance_layout(&class).unwrap();
    m.alloc_instance_obj(&class, &layout).unwrap()
}

fn id(m: &mut Machine, r: JRef) -> Value {
    m.call_method(r, "id", "()I", &[]).unwrap()
}

#[test]
fn namesakes_in_two_scopes_never_share_an_answer() {
    let mut m = machine();
    let objects: Vec<_> = [(0, 1), (3, 2)]
        .into_iter()
        .map(|(pads, id)| {
            let scope = m.open_scope(ScopeId::ROOT);
            m.add_host_classes_in(scope, [("t/J", shape(pads, id))]);
            (instance(&mut m, scope), Value::Int(i32::from(id)))
        })
        .collect();
    for _ in 0..3 {
        let offsets: Vec<u32> = objects.iter().map(|(r, _)| m.field_offset(*r, &NUMBER).unwrap()).collect();
        assert_ne!(offsets[0], offsets[1]);
        for (r, expected) in &objects {
            assert_eq!(id(&mut m, *r), *expected);
            let class = m.runtime_class(*r).unwrap();
            assert_eq!(m.class_scope(m.obj_class_id(*r).unwrap()), Some(class.scope));
        }
    }
}

#[test]
fn a_redefined_class_is_looked_up_again() {
    let mut m = machine();
    m.add_host_classes([("t/J", shape(0, 1))]);
    let old = instance(&mut m, ScopeId::ROOT);
    let before = m.field_offset(old, &NUMBER).unwrap();
    assert_eq!(id(&mut m, old), Value::Int(1));

    m.add_host_classes([("t/J", shape(2, 2))]);
    assert_eq!(id(&mut m, old), Value::Int(1), "a later definition alone changes nothing");
    m.evict_cached_classes(&["t/J"]);
    let new = instance(&mut m, ScopeId::ROOT);
    assert_ne!(m.field_offset(new, &NUMBER).unwrap(), before);
    assert_eq!(id(&mut m, new), Value::Int(2));
}

#[test]
fn offsets_survive_a_collection() {
    let mut m = machine();
    m.add_host_classes([("t/J", shape(1, 7))]);
    let kept = instance(&mut m, ScopeId::ROOT);
    let offset = m.field_offset(kept, &NUMBER).unwrap();
    m.field_set(kept, offset, "I", Value::Int(42)).unwrap();
    for _ in 0..100 {
        instance(&mut m, ScopeId::ROOT);
    }
    m.memory_mut().collect(&[kept]);
    let again = m.field_offset(kept, &NUMBER).unwrap();
    assert_eq!(m.field_get(kept, again, "I").unwrap(), Value::Int(42));
}

#[test]
fn undeclared_fields_fault_every_time() {
    let mut m = machine();
    m.add_host_classes([("t/J", shape(0, 1))]);
    let r = instance(&mut m, ScopeId::ROOT);
    let wrong = [
        FieldName { name: "m", ..NUMBER },
        FieldName { descriptor: "J", ..NUMBER },
        FieldName { owner: "t/K", ..NUMBER },
    ];
    for _ in 0..2 {
        m.field_offset(r, &NUMBER).unwrap();
        for f in &wrong {
            assert!(matches!(m.field_offset(r, f), Err(JavaFault::IncompatibleClassChangeError { .. })), "{f:?}");
        }
        assert!(m.field_offset(JRef::NULL, &NUMBER).is_err());
    }
}
