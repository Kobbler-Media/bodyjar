//! `Class.getResource*` against an xlet's jar, and array copying: neither
//! has a counterpart the JDK-recorded fixtures could reach.

use std::sync::Arc;

use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::{Machine, MapClassLoader, MemoryVfs, Value};

fn machine() -> Machine {
    bdj_corelib::new_machine(Box::new(MapClassLoader::new()))
}

fn reference(value: Option<Value>) -> JRef {
    match value {
        Some(Value::Ref(r)) => r,
        other => panic!("expected a reference, got {other:?}"),
    }
}

fn string(m: &mut Machine, text: &str) -> Value {
    Value::Ref(m.new_string_obj(text).expect("String"))
}

fn text(m: &mut Machine, obj: JRef, method: &str) -> String {
    let value = m.call_method(obj, method, "()Ljava/lang/String;", &[]).expect(method);
    let units = m.str_units_of(reference(Some(value))).expect("String");
    String::from_utf16(&units).expect("UTF-16")
}

/// `java.util.ArrayList` stands in for a disc class in package `java.util`.
#[test]
fn resources_come_from_the_jar_root_the_package_or_the_xlet_home() {
    const JAR: &str = "/BDMV/JAR/00001.jar!/";
    for (home, stored, name, found) in [
        (JAR, "java/util/a.txt", "a.txt", true),
        (JAR, "a.txt", "/a.txt", true),
        (JAR, "a.txt", "a.txt", false),
        (JAR, "java/util/a.txt", "/a.txt", false),
        ("/BDMV/JAR/00001.jar!/app/", "a.txt", "/a.txt", true),
        ("/BDMV/JAR/00001.jar!/app/", "app/a.txt", "/a.txt", true),
    ] {
        let mut m = machine();
        let vfs = Arc::new(MemoryVfs::new());
        let path = format!("{JAR}{stored}");
        vfs.insert(&path, b"Q".to_vec());
        m.set_vfs(vfs);
        m.set_xlet_home(home);
        let class_name = string(&mut m, "java.util.ArrayList");
        let class = m
            .invoke_static("java/lang/Class", "forName", "(Ljava/lang/String;)Ljava/lang/Class;", &[class_name])
            .expect("forName");
        let class = reference(class);
        let arg = string(&mut m, name);
        let mut find = |method: &str, desc: &str| {
            let value = m.call_method(class, method, desc, std::slice::from_ref(&arg));
            reference(Some(value.expect(method)))
        };
        let stream = find("getResourceAsStream", "(Ljava/lang/String;)Ljava/io/InputStream;");
        let url = find("getResource", "(Ljava/lang/String;)Ljava/net/URL;");
        let case = format!("{home} {stored} {name}");
        assert_eq!(!stream.is_null(), found, "{case}");
        assert_eq!(!url.is_null(), found, "{case}");
        if !found {
            continue;
        }
        assert_eq!(m.call_method(stream, "read", "()I", &[]), Ok(Value::Int('Q' as i32)), "{case}");
        assert_eq!(text(&mut m, url, "getFile"), path);
        let opened = m.call_method(url, "openStream", "()Ljava/io/InputStream;", &[]).expect("openStream");
        let opened = reference(Some(opened));
        assert_eq!(m.call_method(opened, "read", "()I", &[]), Ok(Value::Int('Q' as i32)), "{case}");
    }
}

#[test]
fn jar_urls_open_entries_of_a_local_jar() {
    let mut m = machine();
    let vfs = Arc::new(MemoryVfs::new());
    vfs.insert("/BDMV/JAR/00001.jar!/a/b.txt", b"Q".to_vec());
    m.set_vfs(vfs);
    let entry = m.load_class("java/net/URL").expect("URL");
    let layout = m.instance_layout(&entry).expect("layout");
    let url = m.alloc_instance_obj(&entry, &layout).expect("URL");
    let spec = string(&mut m, "jar:file:/BDMV/JAR/00001.jar!/a/b.txt");
    // A constructor's void return comes back as a fault; the stream proves it ran.
    let _ = m.call_method(url, "<init>", "(Ljava/lang/String;)V", &[spec]);
    let stream = m.call_method(url, "openStream", "()Ljava/io/InputStream;", &[]).expect("openStream");
    let stream = reference(Some(stream));
    assert_eq!(m.call_method(stream, "read", "()I", &[]), Ok(Value::Int('Q' as i32)));
}

#[test]
fn arrays_are_copied_not_shared() {
    let mut m = machine();
    let class = m.class_id("[I");
    let array = objmodel::alloc_prim_array(m.memory_mut(), class, 3).expect("int[]");
    m.set_prim_words(array, 0, &[1, 2, 3]).expect("fill");
    let copy = m
        .invoke_static("java/util/Shallow", "copy", "(Ljava/lang/Object;)Ljava/lang/Object;", &[Value::Ref(array)])
        .expect("copy");
    let copy = reference(copy);
    m.set_prim_words(array, 0, &[9]).expect("change the original");
    assert_ne!(copy, array);
    assert_eq!(m.prim_words(copy, 0, 3), Ok(vec![1, 2, 3]));
}
