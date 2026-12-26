//! Two child scopes each define their own `t/J` with a different shape; only `A`'s reaches
//! `t/Marker`, through the root's `t/Base`.

mod common;

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{MapClassLoader, Machine, Value};
use common::{Assembler, Field};

const PUB: u16 = 0x0001;
const PUB_INTERFACE: u16 = 0x0001 | 0x0200 | 0x0400;

fn field(a: &mut Assembler, name: &str, desc: &str) -> Field {
    Field {
        access: PUB,
        name_idx: a.utf8(name),
        desc_idx: a.utf8(desc),
    }
}

fn marker_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("t/Marker");
    let obj_idx = a.class("java/lang/Object");
    a.build_opts(this_idx, Some(obj_idx), PUB_INTERFACE, &[], &[], &[], 52)
}

fn base_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("t/Base");
    let obj_idx = a.class("java/lang/Object");
    let marker_idx = a.class("t/Marker");
    a.build_opts(this_idx, Some(obj_idx), 0x0031, &[], &[], &[marker_idx], 52)
}

fn j_shape_a() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("t/J");
    let base_idx = a.class("t/Base");
    let f = field(&mut a, "a", "Ljava/lang/Object;");
    a.build(this_idx, Some(base_idx), 0x0031, &[f], &[])
}

fn j_shape_b() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("t/J");
    let obj_idx = a.class("java/lang/Object");
    let fb = field(&mut a, "b", "I");
    let fc = field(&mut a, "c", "Ljava/lang/Object;");
    a.build(this_idx, Some(obj_idx), 0x0031, &[fb, fc], &[])
}

fn two_scope_machine() -> (Machine, ScopeId, ScopeId) {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert("t/Marker", marker_bytes());
    loader.insert("t/Base", base_bytes());
    let mut m = Machine::new(Box::new(loader));
    let a = m.open_scope(ScopeId::ROOT);
    let b = m.open_scope(ScopeId::ROOT);
    m.add_host_classes_in(a, [("t/J", j_shape_a())]);
    m.add_host_classes_in(b, [("t/J", j_shape_b())]);
    (m, a, b)
}

fn shape(m: &mut Machine, entry: &Arc<bdj_vm::resolve::ClassEntry>) -> Vec<String> {
    let layout = m.instance_layout(entry).expect("layout");
    layout.fields.iter().map(|f| f.name.clone()).collect()
}

#[test]
fn two_scopes_define_differently_shaped_j() {
    let (mut m, a, b) = two_scope_machine();

    assert_eq!(m.scope_parent(a), Some(ScopeId::ROOT));
    assert_eq!(m.scope_parent(b), Some(ScopeId::ROOT));

    let ja = m.load_class_in(a, "t/J").expect("A's t/J");
    let jb = m.load_class_in(b, "t/J").expect("B's t/J");
    assert_eq!(ja.name, "t/J");
    assert_eq!(jb.name, "t/J");
    assert_eq!(ja.scope, a, "A's t/J is defined in scope A");
    assert_eq!(jb.scope, b, "B's t/J is defined in scope B");
    assert!(
        !Arc::ptr_eq(&ja, &jb),
        "the two t/J are two entries, not one"
    );

    // A parent's names resolve from a child, but the root never sees a child's.
    let base = m.load_class_in(a, "t/Base").expect("delegated t/Base");
    assert_eq!(base.scope, ScopeId::ROOT, "t/Base is ROOT-defined");
    let object = m
        .load_class_in(b, "java/lang/Object")
        .expect("delegated Object");
    assert_eq!(object.scope, ScopeId::ROOT);
    assert!(
        m.load_class("t/J").is_err(),
        "the root must NOT see a child scope's t/J"
    );

    let id_a = m.class_id_in(a, "t/J");
    let id_b = m.class_id_in(b, "t/J");
    assert_ne!(id_a, id_b, "two scopes' t/J are two registry ids");
    assert_eq!(m.class_scope(id_a), Some(a));
    assert_eq!(m.class_scope(id_b), Some(b));

    let layout_a = m.instance_layout(&ja).expect("A layout");
    let layout_b = m.instance_layout(&jb).expect("B layout");
    assert_eq!(
        shape(&mut m, &ja),
        vec!["a".to_string()],
        "scope A's t/J layout"
    );
    assert_eq!(
        shape(&mut m, &jb),
        vec!["b".to_string(), "c".to_string()],
        "scope B's t/J layout"
    );
    let obj_a = m.alloc_instance_obj(&ja, &layout_a).expect("alloc A's j");
    let obj_b = m.alloc_instance_obj(&jb, &layout_b).expect("alloc B's j");
    assert_ne!(obj_a, obj_b);
    assert_eq!(
        m.obj_class_id(obj_a).expect("id of A's object"),
        id_a,
        "A's object is stamped with scope A's id"
    );
    assert_eq!(
        m.obj_class_id(obj_b).expect("id of B's object"),
        id_b,
        "B's object is stamped with scope B's id"
    );
    // `runtime_type_name` still gives the plain name.
    assert_eq!(m.runtime_type_name(obj_a).expect("rt name a"), "t/J");
    assert_eq!(m.runtime_type_name(obj_b).expect("rt name b"), "t/J");

    let payload = m.new_string_obj("payload").expect("string");
    let off_a = layout_a.offsets[obj_a_slot(&layout_a, "a")];
    m.field_set(obj_a, off_a, "Ljava/lang/Object;", Value::Ref(payload))
        .expect("field set on A's object");
    assert_eq!(
        m.field_get(obj_a, off_a, "Ljava/lang/Object;").expect("field get"),
        Value::Ref(payload),
        "A's object round-trips its reference field by handle bits"
    );
    let off_b = layout_b.offsets[obj_b_slot(&layout_b, "b", "I")];
    m.field_set(obj_b, off_b, "I", Value::Int(7)).expect("int field set");
    assert_eq!(
        m.field_get(obj_b, off_b, "I").expect("int field get"),
        Value::Int(7),
        "B's object reads its own shaped field"
    );
    let off_c = layout_b.offsets[obj_b_slot(&layout_b, "c", "Ljava/lang/Object;")];
    assert_eq!(
        m.field_get(obj_b, off_c, "Ljava/lang/Object;").expect("ref field get"),
        Value::Ref(JRef::NULL),
        "B's object's reference field starts null"
    );

    let marker = m.load_class("t/Marker").expect("t/Marker");
    assert!(
        m.is_subtype(&ja, &marker),
        "A's t/J implements t/Marker through the parent scope's t/Base"
    );
    assert!(
        !m.is_subtype(&jb, &marker),
        "B's t/J does not implement t/Marker"
    );
    assert!(
        m.assignable(&Value::Ref(obj_a), "t/Marker", ScopeId::ROOT)
            .expect("assignable a->Marker"),
        "instanceof through the parent-scope interface: true"
    );
    assert!(
        !m.assignable(&Value::Ref(obj_b), "t/Marker", ScopeId::ROOT)
            .expect("assignable b->Marker"),
        "instanceof through the parent-scope interface: false"
    );
    assert!(
        m.assignable(&Value::Ref(obj_a), "t/Base", ScopeId::ROOT)
            .expect("assignable a->Base")
    );
    assert!(
        !m.assignable(&Value::Ref(obj_b), "t/Base", ScopeId::ROOT)
            .expect("assignable b->Base"),
        "B's t/J is not a t/Base"
    );
    assert!(
        m.assignable(&Value::Ref(obj_a), "java/lang/Object", ScopeId::ROOT)
            .expect("assignable a->Object")
    );
    for (scope, same) in [(a, true), (b, false)] {
        assert_eq!(m.assignable(&Value::Ref(obj_a), "t/J", scope).expect("assignable a->J"), same);
    }

    let class_a = m
        .class_object_pub_in(a, "t/J")
        .expect("Class object A");
    let class_b = m
        .class_object_pub_in(b, "t/J")
        .expect("Class object B");
    assert_ne!(class_a, class_b, "two scopes' Class objects differ");
    let class_a2 = m
        .class_object_pub_in(a, "t/J")
        .expect("Class object A again");
    assert_eq!(class_a, class_a2, "the (scope, name) Class is cached");
}

fn obj_a_slot(layout: &bdj_vm::objects::InstanceLayout, name: &str) -> usize {
    layout
        .fields
        .iter()
        .find(|f| f.name == name)
        .expect("field present")
        .slot
}

fn obj_b_slot(layout: &bdj_vm::objects::InstanceLayout, name: &str, desc: &str) -> usize {
    layout
        .fields
        .iter()
        .find(|f| f.name == name && f.descriptor == desc)
        .expect("field present")
        .slot
}