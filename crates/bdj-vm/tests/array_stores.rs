//! Storing into an array asks the class it was created with, on both tiers, even when the
//! storing code cannot name that class.

mod common;

use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, Value, VmError};
use common::{u2, Assembler, Method};

const OBJECT: &str = "java/lang/Object";
const MAKE: &str = "()Ljava/lang/Object;";
const PUT: &str = "([Ljava/lang/Object;Ljava/lang/Object;)V";

fn class(name: &str, parent: &str, methods: impl Fn(&mut Assembler) -> Vec<(&'static str, &'static str, Vec<u8>)>) -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, parent) = (a.class(name), a.class(parent));
    let methods: Vec<Method> = methods(&mut a)
        .into_iter()
        .map(|(name, desc, code)| Method::java(9, a.utf8(name), a.utf8(desc), 3, 2, code))
        .collect();
    a.build(this, Some(parent), 0x21, &[], &methods)
}

fn made(op: u8, class: u16) -> Vec<u8> {
    let mut code = vec![0x04];
    if op == 0xbb {
        code.clear();
    }
    code.extend(u2(op, class));
    code.push(0xb0);
    code
}

#[test]
fn a_root_class_stores_into_an_applications_array() {
    for checked in [false, true] {
        let mut m = common::fixture_machine();
        common::install_corelib(&mut m);
        m.set_checked_only(checked);
        m.add_host_classes([(
            "t/Store",
            class("t/Store", OBJECT, |_| vec![("put", PUT, vec![0x2a, 0x03, 0x2b, 0x53, 0xb1])]),
        )]);
        let scope = m.open_scope(ScopeId::ROOT);
        let app = class("t/App", OBJECT, |a| {
            let (kind, item) = (a.class("t/Kind"), a.class("t/Item"));
            vec![("kinds", MAKE, made(0xbd, kind)), ("item", MAKE, made(0xbb, item)), ("items", MAKE, made(0xbd, item))]
        });
        let kind = class("t/Kind", OBJECT, |_| vec![]);
        let item = class("t/Item", "t/Kind", |_| vec![]);
        m.add_host_classes_in(scope, [("t/App", app), ("t/Kind", kind), ("t/Item", item)]);

        let mut make = |what: &str| m.invoke_static_in(scope, "t/App", what, MAKE, &[]).unwrap().unwrap();
        let (kinds, item, items) = (make("kinds"), make("item"), make("items"));
        for _ in 0..2 {
            for (array, value, fits) in [(&kinds, &item, true), (&items, &item, true), (&items, &kinds, false)] {
                let stored = m.invoke_static("t/Store", "put", PUT, &[array.clone(), value.clone()]);
                match stored {
                    Ok(_) => assert!(fits, "checked {checked}: stored a stranger"),
                    Err(VmError::Java(JavaFault::ArrayStoreException)) => assert!(!fits, "checked {checked}"),
                    Err(VmError::Thrown(t)) => {
                        assert!(!fits && t.class_name == "java/lang/ArrayStoreException", "checked {checked}: {}", t.class_name)
                    }
                    Err(e) => panic!("checked {checked}: {e:?}"),
                }
            }
            let Value::Ref(array) = kinds else { panic!("no array") };
            assert!(!m.ref_slot(array, 0).unwrap().is_null());
        }
    }
}
