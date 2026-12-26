//! Text measurement through `Font` and `Toolkit.getFontMetrics`, against advances worked out by
//! hand from the bundled faces' `hmtx` tables.

use bdj_platform::harness::Harness;
use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Value, VmError};

fn reference(v: Value) -> JRef {
    match v {
        Value::Ref(r) if !r.is_null() => r,
        other => panic!("expected an object, got {other:?}"),
    }
}

fn metrics(h: &mut Harness, family: &str, size: i32) -> JRef {
    let entry = h.machine.load_class("java/awt/Font").expect("Font");
    let layout = h.machine.instance_layout(&entry).expect("layout");
    let font = h.machine.alloc_instance_obj(&entry, &layout).expect("alloc");
    let name = h.machine.new_string_obj(family).expect("string");
    let args = [Value::Ref(name), Value::Int(0), Value::Int(size)];
    match h.machine.call_method(font, "<init>", "(Ljava/lang/String;II)V", &args) {
        Ok(_) => {}
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what }))
            if what.ends_with("returned void") => {}
        Err(e) => panic!("Font.<init>: {e}"),
    }
    let toolkit = h
        .machine
        .invoke_static("java/awt/Toolkit", "getDefaultToolkit", "()Ljava/awt/Toolkit;", &[])
        .expect("toolkit")
        .expect("toolkit");
    let desc = "(Ljava/awt/Font;)Ljava/awt/FontMetrics;";
    let args = [Value::Ref(font)];
    reference(h.machine.call_method(reference(toolkit), "getFontMetrics", desc, &args).expect("metrics"))
}

fn char_width(h: &mut Harness, fm: JRef, c: char) -> i32 {
    match h.machine.call_method(fm, "charWidth", "(C)I", &[Value::Int(c as i32)]) {
        Ok(Value::Int(w)) => w,
        other => panic!("charWidth: {other:?}"),
    }
}

fn string_width(h: &mut Harness, fm: JRef, s: &str) -> i32 {
    let s = h.machine.new_string_obj(s).expect("string");
    match h.machine.call_method(fm, "stringWidth", "(Ljava/lang/String;)I", &[Value::Ref(s)]) {
        Ok(Value::Int(w)) => w,
        other => panic!("stringWidth: {other:?}"),
    }
}

#[test]
fn advances_come_from_the_face_and_size() {
    let mut h = Harness::new(Vec::new());
    for (family, size, chars, text) in [
        ("Arial", 24, &[('P', 16), ('M', 20), ('i', 5), ('\u{4E00}', 0)][..], ("PLAY", 61)),
        ("Times", 24, &[('M', 21), ('P', 13), ('i', 7), ('l', 7)], ("Pi", 20)),
        ("Courier", 24, &[('M', 14), ('i', 14), (' ', 14)], ("MENU", 56)),
        ("Arial", 12, &[('P', 8)], ("P", 8)),
        // An unknown family gets the default face; an unmapped character takes no room.
        ("NoSuchFamily", 24, &[('P', 16)], ("P\u{4E00}Y", 32)),
    ] {
        let fm = metrics(&mut h, family, size);
        for (c, want) in chars {
            assert_eq!(char_width(&mut h, fm, *c), *want, "{family} {size} {c:?}");
        }
        assert_eq!(string_width(&mut h, fm, text.0), text.1, "{family} {size} {:?}", text.0);
    }
}
