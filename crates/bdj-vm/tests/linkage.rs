//! Symbolic resolution of fields and methods, on both tiers, for classes of the root
//! scope and for classes of an application's own scope.

mod common;

use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, Machine, Value, VmError};
use common::{u2, Assembler, Method};

const FIXTURE: &str = "exec/Linkage";
const CLASSES: [(&str, &str); 8] = [
    (FIXTURE, "Linkage.class"),
    ("exec/Linkage$Top", "Linkage$Top.class"),
    ("exec/Linkage$Left", "Linkage$Left.class"),
    ("exec/Linkage$Right", "Linkage$Right.class"),
    ("exec/Linkage$Base", "Linkage$Base.class"),
    ("exec/Linkage$Impl", "Linkage$Impl.class"),
    ("exec/Linkage$Named", "Linkage$Named.class"),
    ("exec/Linkage$Quiet", "Linkage$Quiet.class"),
];
const OBJECT: &str = "java/lang/Object";
const USER: &str = "t/Use";

#[derive(Copy, Clone, PartialEq)]
enum Use {
    GetStatic,
    PutStatic,
    GetField,
    Virtual,
    Interface,
}

/// `static T run(Object it)`: one instruction on `class.name`, with `it` as the receiver and
/// every argument.
fn user(what: Use, class: &str, name: &str, desc: &str) -> (String, Vec<u8>) {
    let mut a = Assembler::new();
    let this = a.class(USER);
    let object = a.class(OBJECT);
    let (owner, member) = (a.class(class), a.name_and_type(name, desc));
    let mut code = vec![0x2a; if what == Use::GetStatic { 0 } else { 1 }];
    let mut result = desc.to_string();
    match what {
        Use::GetStatic => code.extend(u2(0xb2, a.fieldref(owner, member))),
        Use::PutStatic => {
            code = vec![0x08];
            code.extend(u2(0xb3, a.fieldref(owner, member)));
            code.extend(u2(0xb2, a.fieldref(owner, member)));
        }
        Use::GetField => code.extend(u2(0xb4, a.fieldref(owner, member))),
        Use::Virtual | Use::Interface => {
            let params = usize::from(!desc.starts_with("()"));
            code.extend(vec![0x2a; params]);
            result = desc[desc.find(')').unwrap() + 1..].to_string();
            if what == Use::Virtual {
                code.extend(u2(0xb6, a.methodref(owner, member)));
            } else {
                code.extend(u2(0xb9, a.interface_methodref(owner, member)));
                code.extend([params as u8 + 1, 0]);
            }
        }
    }
    code.push(match result.as_str() {
        "V" => 0xb1,
        "I" | "Z" => 0xac,
        _ => 0xb0,
    });
    let desc = format!("(L{OBJECT};){result}");
    let method = Method::java(9, a.utf8("run"), a.utf8(&desc), 4, 1, code);
    (desc, a.build(this, Some(object), 0x21, &[], &[method]))
}

struct World {
    m: Machine,
    scope: ScopeId,
}

impl World {
    fn all() -> impl Iterator<Item = World> {
        [(false, false), (true, false), (false, true), (true, true)].into_iter().map(|(checked, scoped)| {
            let mut m = common::fixture_machine();
            common::install_corelib(&mut m);
            m.set_checked_only(checked);
            let scope = if scoped { m.open_scope(ScopeId::ROOT) } else { ScopeId::ROOT };
            let mut w = World { m, scope };
            for (name, file) in CLASSES {
                w.define(name, common::read_fixture(file));
            }
            w
        })
    }

    fn define(&mut self, name: &'static str, bytes: Vec<u8>) {
        if self.scope == ScopeId::ROOT {
            self.m.add_host_classes([(name, bytes)]);
        } else {
            self.m.add_host_classes_in(self.scope, [(name, bytes)]);
        }
    }

    fn call(&mut self, method: &str, desc: &str, args: &[Value]) -> Result<Value, VmError> {
        self.m.invoke_static_in(self.scope, FIXTURE, method, desc, args).map(Option::unwrap)
    }

    fn text(&mut self, method: &str) -> String {
        match self.call(method, "()Ljava/lang/String;", &[]) {
            Ok(Value::Ref(r)) => self.string(r),
            other => format!("{method}: {other:?}"),
        }
    }

    fn string(&self, r: bdj_vm::mem::JRef) -> String {
        String::from_utf16(&self.m.str_units_of(r).unwrap()).unwrap()
    }

    fn made_by(&mut self, method: &str) -> Value {
        self.call(method, "()Ljava/lang/Object;", &[]).unwrap()
    }

    /// Run one instruction twice, as resolved and as remembered.
    fn uses(&mut self, what: Use, class: &str, name: &str, desc: &str, it: &Value) -> Result<Option<Value>, VmError> {
        let (run, bytes) = user(what, class, name, desc);
        self.m.evict_cached_classes(&[USER]);
        self.define(USER, bytes);
        let args = std::slice::from_ref(it);
        let first = self.m.invoke_static_in(self.scope, USER, "run", &run, args);
        let again = self.m.invoke_static_in(self.scope, USER, "run", &run, args);
        let shape = |r: &Result<Option<Value>, VmError>| match r {
            Ok(Some(Value::Ref(r))) => format!("null {}", r.is_null()),
            Ok(other) => format!("{other:?}"),
            Err(_) => "fault".into(),
        };
        assert_eq!(shape(&first), shape(&again), "{class}.{name}");
        first
    }
}

const NULL: Value = Value::Ref(bdj_vm::mem::JRef::NULL);

#[test]
fn a_static_field_is_found_and_initializes_only_its_declarer() {
    let cases = [
        ("Impl", "OWN", 500, "Base Base Impl "),
        ("Impl", "BASE", 401, "Base Base "),
        ("Impl", "LEFT", 200, "Left "),
        ("Impl", "TOP", 100, "Top Top "),
        ("Impl", "RIGHT", 300, "Right "),
        ("Impl", "SAME", 101, "Top Top "),
        ("Base", "RIGHT", 300, "Right "),
        ("Base", "SAME", 400, "Base Base "),
        ("Left", "TOP", 100, "Top Top "),
        ("Top", "TOP", 100, "Top Top "),
    ];
    for (class, name, value, log) in cases {
        for mut w in World::all() {
            let got = w.uses(Use::GetStatic, &format!("{FIXTURE}${class}"), name, "I", &NULL);
            assert_eq!(got.unwrap(), Some(Value::Int(value)), "{class}.{name}");
            assert_eq!(w.text("log"), log, "{class}.{name}");
        }
    }
}

#[test]
fn a_static_store_through_a_subclass_reaches_the_declarer() {
    for mut w in World::all() {
        let got = w.uses(Use::PutStatic, "exec/Linkage$Impl", "BASE", "I", &NULL);
        assert_eq!(got.unwrap(), Some(Value::Int(5)));
        assert_eq!(w.text("log"), "Base Base ");
        let base = w.m.load_class_in(w.scope, "exec/Linkage$Base").unwrap();
        let slot = base.static_fields.iter().find(|f| f.name == "BASE").unwrap().slot;
        assert_eq!(base.statics.get(usize::from(slot)), Some(Value::Int(5)));
    }
}

#[test]
fn field_references_that_do_not_fit_fault() {
    let no_field = |e: &VmError| matches!(e, VmError::Java(JavaFault::NoSuchFieldError { .. }));
    let changed = |e: &VmError| matches!(e, VmError::Java(JavaFault::IncompatibleClassChangeError { .. }));
    let null = |e: &VmError| matches!(e, VmError::Java(JavaFault::NullPointerException));
    type Check<'a> = &'a dyn Fn(&VmError) -> bool;
    let cases: [(Use, &str, &str, Check); 8] = [
        (Use::GetStatic, "missing", "I", &no_field),
        (Use::GetStatic, "OWN", "J", &no_field),
        (Use::GetStatic, "own", "I", &changed),
        (Use::GetStatic, "inherited", "I", &changed),
        (Use::GetField, "missing", "I", &no_field),
        (Use::GetField, "TOP", "I", &changed),
        (Use::GetField, "OWN", "I", &changed),
        (Use::GetField, "inherited", "I", &null),
    ];
    for (what, name, desc, fits) in cases {
        for mut w in World::all() {
            let e = w.uses(what, "exec/Linkage$Impl", name, desc, &NULL).unwrap_err();
            assert!(fits(&e), "{name} {desc}: {e:?}");
            assert_eq!(w.text("log"), "", "{name}");
        }
    }
}

#[test]
fn an_inherited_instance_field_is_read_through_the_subclass() {
    for mut w in World::all() {
        let it = w.made_by("impl");
        for (name, value) in [("inherited", 7), ("own", 8)] {
            let got = w.uses(Use::GetField, "exec/Linkage$Impl", name, "I", &it);
            assert_eq!(got.unwrap(), Some(Value::Int(value)));
        }
    }
}

#[test]
fn arrays_answer_the_methods_of_object() {
    for mut w in World::all() {
        assert_eq!(w.text("clones"), "truefalse2b45310995116277761.53.5xnulltrue22truefalsetrue0");
        assert_eq!(w.text("monitors"), "unowned done");
        assert_eq!(
            w.text("objectMethods"),
            "true false true true true [I [[Lexec.Linkage$Impl; java.lang.String"
        );
        assert_eq!(w.text("arraysInNatives"), "1 found null true true");
        let array = w.made_by("impls");
        let class = "[Lexec/Linkage$Impl;";
        let copy = w.uses(Use::Virtual, class, "clone", "()Ljava/lang/Object;", &array);
        assert!(copy.is_ok_and(|c| c != Some(array.clone())));
    }
}

#[test]
fn a_method_of_object_is_callable_through_an_array_class_or_interface() {
    for mut w in World::all() {
        let (array, quiet) = (w.made_by("impls"), w.made_by("quiet"));
        let receivers = [
            (Use::Virtual, "[Lexec/Linkage$Impl;", &array),
            (Use::Virtual, OBJECT, &array),
            (Use::Interface, "java/lang/Cloneable", &array),
            (Use::Interface, "java/io/Serializable", &array),
            (Use::Interface, "exec/Linkage$Named", &quiet),
        ];
        for (what, class, it) in receivers {
            let mut ask = |name: &str, desc: &str| w.uses(what, class, name, desc, it).unwrap_or_else(|e| panic!("{class}.{name}: {e:?}"));
            let hash = ask("hashCode", "()I");
            let equal = ask("equals", "(Ljava/lang/Object;)Z");
            let class_object = ask("getClass", "()Ljava/lang/Class;");
            let shown = ask("toString", "()Ljava/lang/String;");
            assert_eq!(equal, Some(Value::Int(1)), "{class}");
            let (Some(Value::Ref(c)), Some(Value::Ref(shown))) = (class_object, shown) else { panic!("{class}") };
            let (is_array, name) = (*it == array, w.m.class_obj_name(c).unwrap());
            assert_eq!(name, if is_array { "[Lexec/Linkage$Impl;" } else { "exec/Linkage$Quiet" });
            assert_eq!(hash == Some(Value::Int(77)), !is_array);
            assert_eq!(w.string(shown) == "quiet", !is_array);
        }
    }
}

#[test]
fn an_interface_call_still_needs_the_interface_and_the_method() {
    for mut w in World::all() {
        let array = w.made_by("impls");
        let e = w.uses(Use::Interface, "exec/Linkage$Named", "hashCode", "()I", &array).unwrap_err();
        assert!(matches!(e, VmError::Java(JavaFault::IncompatibleClassChangeError { .. })), "{e:?}");
        let quiet = w.made_by("quiet");
        for name in ["missing", "finalize"] {
            let e = w.uses(Use::Interface, "exec/Linkage$Named", name, "()V", &quiet).unwrap_err();
            assert!(matches!(e, VmError::Java(JavaFault::NoSuchMethodError { .. })), "{name}: {e:?}");
        }
    }
}

#[test]
fn string_constants_are_the_interned_literal() {
    for (class, name, text) in [("Named", "NAME", "constant"), ("Quiet", "NAME", "constant"), ("Impl", "TEXT", "text")] {
        for mut w in World::all() {
            let class = format!("{FIXTURE}${class}");
            let got = w.uses(Use::GetStatic, &class, name, "Ljava/lang/String;", &NULL).unwrap();
            let Some(Value::Ref(r)) = got else { panic!("{class}: {got:?}") };
            assert!(!r.is_null(), "{class}.{name}");
            assert_eq!(w.string(r), text);
            let same = w.call("interned", "(Ljava/lang/Object;)Z", &[Value::Ref(r)]).unwrap();
            assert_eq!(same, Value::Int(i32::from(text == "constant")));
        }
    }
}

#[test]
fn reflection_and_class_objects_agree_with_the_jdk() {
    for mut w in World::all() {
        for (method, expected) in [
            ("reflection", "constant 42 text quiet 500 8"),
            ("identities", "true true true true true true true true true"),
            ("arrayTypes", "true true false true refused true"),
        ] {
            assert_eq!(w.text(method), expected, "scope {:?}", w.scope);
        }
    }
}
