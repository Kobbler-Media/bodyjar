//! Loaded classes are gone once the machine is.

mod common;

use std::sync::Arc;

use bdj_vm::Value;

#[test]
fn no_class_outlives_its_machine() {
    for checked in [false, true] {
        let mut m = common::fixture_machine();
        common::install_corelib(&mut m);
        m.set_checked_only(checked);
        for (class, method, result) in [
            ("exec/Hier", "virtualDispatch", 5416),
            ("exec/Hier", "ifaceDispatch", 320315),
            ("exec/Colls", "alSurface", 16383),
        ] {
            assert_eq!(m.invoke_static(class, method, "()I", &[]).unwrap(), Some(Value::Int(result)));
        }
        let names = ["exec/Hier", "exec/Square", "exec/RedCircle", "java/lang/Object", "java/util/ArrayList"];
        let classes = names.map(|name| Arc::downgrade(&m.load_class(name).unwrap()));
        drop(m);
        for (name, class) in names.iter().zip(classes) {
            assert_eq!(class.strong_count(), 0, "{name}, checked {checked}");
        }
    }
}
