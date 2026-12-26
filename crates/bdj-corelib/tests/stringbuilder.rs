use bdj_corelib::emitter::{ClassBuilder, ACCESS_PUBLIC};
use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, MapClassLoader, Value, VmError};

fn object_bytes() -> Vec<u8> {
    ClassBuilder::new().build("java/lang/Object", None, ACCESS_PUBLIC)
}

fn world() -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_bytes());
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut machine = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut machine);
    machine
}

fn instance(m: &mut Machine, class: &str) -> JRef {
    let entry = m
        .load_class(class)
        .unwrap_or_else(|e| panic!("{class}: {e}"));
    let layout = m.instance_layout(&entry).expect("instance layout");
    m.alloc_instance_obj(&entry, &layout)
        .expect("instance alloc")
}

fn string(m: &mut Machine, value: &str) -> JRef {
    m.new_string_obj(value).expect("String alloc")
}

fn builder_field_offset(m: &mut Machine, field: &str, desc: &str) -> u32 {
    let entry = m
        .load_class("java/lang/StringBuilder")
        .expect("builder class");
    let layout = m.instance_layout(&entry).expect("builder layout");
    let slot = layout
        .slot_of(field, desc, "java/lang/StringBuilder")
        .expect("builder field slot");
    layout.offsets[slot]
}

fn builder_value(m: &mut Machine, builder: JRef) -> JRef {
    let off = builder_field_offset(m, "value", "[C");
    match m.field_get(builder, off, "[C").expect("builder value") {
        Value::Ref(value) => value,
        other => panic!("expected value array, got {other:?}"),
    }
}

fn append(m: &mut Machine, builder: JRef, value: &str) {
    let value = string(m, value);
    m.call_method(
        builder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        &[Value::Ref(value)],
    )
    .expect("builder append");
}

fn builder_text(m: &mut Machine, builder: JRef) -> String {
    let value = m
        .call_method(builder, "toString", "()Ljava/lang/String;", &[])
        .expect("builder toString");
    match value {
        Value::Ref(value) => {
            let units = m.str_units_of(value).expect("String content");
            bdj_vm::objects::str_from_utf16(&units)
        }
        other => panic!("expected String, got {other:?}"),
    }
}

#[test]
fn spare_capacity_is_not_confused_with_logical_length_during_growth() {
    let mut m = world();
    let builder = instance(&mut m, "java/lang/StringBuilder");
    m.call_method(builder, "<init>", "(I)V", &[Value::Int(16)])
        .expect("capacity constructor");

    append(&mut m, builder, "abc");
    let value = builder_value(&mut m, builder);
    assert_eq!(m.arr_len_of(value).expect("value length"), 16);
    assert_eq!(builder_text(&mut m, builder), "abc");

    // The capacity of 16 doubles, not the three units in use.
    let tail = "x".repeat(14);
    append(&mut m, builder, &tail);
    let value = builder_value(&mut m, builder);
    assert_eq!(m.arr_len_of(value).expect("grown value length"), 32);
    assert_eq!(builder_text(&mut m, builder), format!("abc{tail}"));
}

#[test]
fn hostile_count_is_a_clean_state_fault() {
    let mut m = world();
    let builder = instance(&mut m, "java/lang/StringBuilder");
    m.call_method(builder, "<init>", "(I)V", &[Value::Int(4)])
        .expect("capacity constructor");
    append(&mut m, builder, "abc");

    let count_off = builder_field_offset(&mut m, "count", "I");
    m.field_set(builder, count_off, "I", Value::Int(5))
        .expect("hostile count fixture");
    let error = m
        .call_method(builder, "length", "()I", &[])
        .expect_err("count above capacity must fault");
    assert!(
        matches!(
            error,
            VmError::Java(JavaFault::IncompatibleClassChangeError { .. })
        ),
        "unexpected hostile-count fault: {error:?}"
    );
}
