//! Shared helpers for the `bdj-vm` tests: fixtures, the expected results table and a small class
//! file assembler.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;

use bdj_vm::{MapClassLoader, Machine, Value};

pub fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

pub const FIXTURES: [(&str, &str); 46] = [
    ("exec/Arr", "Arr.class"),
    ("exec/BlueShape", "BlueShape.class"),
    ("exec/Colls", "Colls.class"),
    ("exec/Colls$Kv", "Colls$Kv.class"),
    ("exec/Colls$MyEvent", "Colls$MyEvent.class"),
    ("exec/Colls$Rev", "Colls$Rev.class"),
    ("exec/Colls$RevStr", "Colls$RevStr.class"),
    ("exec/Calc", "Calc.class"),
    ("exec/Circle", "Circle.class"),
    ("exec/Colorable", "Colorable.class"),
    ("exec/Colored", "Colored.class"),
    ("exec/DeepRed", "DeepRed.class"),
    ("exec/Flow", "Flow.class"),
    ("exec/Hide", "Hide.class"),
    ("exec/Hide$H2", "Hide$H2.class"),
    ("exec/Hide$H3", "Hide$H3.class"),
    ("exec/Hide$HS", "Hide$HS.class"),
    ("exec/Hide$Sub", "Hide$Sub.class"),
    ("exec/Hide$Sup", "Hide$Sup.class"),
    ("exec/Maps", "Maps.class"),
    ("exec/Io", "Io.class"),
    ("exec/Io$FilterIn", "Io$FilterIn.class"),
    ("exec/Io$FilterOut", "Io$FilterOut.class"),
    ("exec/Jar", "Jar.class"),
    ("exec/Hier", "Hier.class"),
    ("exec/Lang", "Lang.class"),
    ("exec/MultiCatch", "MultiCatch.class"),
    ("exec/NativeHost", "NativeHost.class"),
    ("exec/NativeStub", "NativeStub.class"),
    ("exec/RedCircle", "RedCircle.class"),
    ("exec/Shape", "Shape.class"),
    ("exec/Square", "Square.class"),
    ("exec/Strings", "Strings.class"),
    ("exec/SubA", "SubA.class"),
    ("exec/SubB", "SubB.class"),
    ("exec/Super", "Super.class"),
    ("exec/Try", "Try.class"),
    ("exec/Try$CloseExc", "Try$CloseExc.class"),
    ("exec/Try$Exc", "Try$Exc.class"),
    ("exec/Try$Res", "Try$Res.class"),
    ("exec/Try$RtExc", "Try$RtExc.class"),
    ("exec/Try$SubExc", "Try$SubExc.class"),
    ("exec/TryNative", "TryNative.class"),
    ("exec/Throwy", "Throwy.class"),
    ("exec/Throwy$Nest", "Throwy$Nest.class"),
    ("bench/Bench", "Bench.class"),
];

pub fn read_fixture(file: &str) -> Vec<u8> {
    fs::read(tests_dir().join(file))
        .unwrap_or_else(|e| panic!("fixture {file}: {e} (run tests/fixtures/gen.sh)"))
}

/// A `java/lang/Object` with no superclass, an empty `<init>` and `getClass`.
pub fn object_class_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("java/lang/Object");
    let init_name = a.utf8("<init>");
    let init_desc = a.utf8("()V");
    let init = Method::java(0x0001, init_name, init_desc, 0, 1, vec![0xb1]);
    // Declared so that `getClass` call sites resolve to the native corelib registers.
    let gc_name = a.utf8("getClass");
    let gc_desc = a.utf8("()Ljava/lang/Class;");
    let get_class = Method::native(0x0001 | 0x0100, gc_name, gc_desc);
    a.build(this_idx, None, 0x0001, &[], &[init, get_class])
}

const STUB_NATIVE_ACCESS: u16 = 0x0001 | 0x0008 | 0x0100;

/// A `java/lang` class whose methods are all static natives, implemented by
/// [`register_jdk_stub_natives`].
fn jdk_stub_bytes(class: &str, methods: &[(&str, &str)]) -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class(class);
    let ms: Vec<Method> = methods
        .iter()
        .map(|(name, desc)| {
            let n = a.utf8(name);
            let d = a.utf8(desc);
            Method::native(STUB_NATIVE_ACCESS, n, d)
        })
        .collect();
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

pub fn jdk_stub_classes() -> Vec<(&'static str, Vec<u8>)> {
    let int_methods = [
        ("compare", "(II)I"),
        ("signum", "(I)I"),
        ("numberOfLeadingZeros", "(I)I"),
        ("numberOfTrailingZeros", "(I)I"),
        ("reverse", "(I)I"),
        ("rotateLeft", "(II)I"),
    ];
    let long_methods = [("compare", "(JJ)I")];
    let float_methods = [
        ("floatToRawIntBits", "(F)I"),
        ("intBitsToFloat", "(I)F"),
    ];
    let double_methods = [("doubleToRawLongBits", "(D)J")];
    let mut out = Vec::new();
    for (name, methods) in [
        ("java/lang/Integer", &int_methods[..]),
        ("java/lang/Long", &long_methods[..]),
        ("java/lang/Float", &float_methods[..]),
        ("java/lang/Double", &double_methods[..]),
    ] {
        out.push((name, jdk_stub_bytes(name, methods)));
    }
    out
}

/// The results must match a real JDK exactly, since expected.txt comes from one.
pub fn register_jdk_stub_natives(machine: &mut Machine) {
    fn int_arg(args: &[Value], i: usize) -> Result<i32, bdj_vm::JavaFault> {
        match args.get(i) {
            Some(Value::Int(v)) => Ok(*v),
            _ => Err(bdj_vm::JavaFault::IncompatibleClassChangeError {
                what: "jdk stub native called with a non-int argument".into(),
            }),
        }
    }
    fn long_arg(args: &[Value], i: usize) -> Result<i64, bdj_vm::JavaFault> {
        match args.get(i) {
            Some(Value::Long(v)) => Ok(*v),
            _ => Err(bdj_vm::JavaFault::IncompatibleClassChangeError {
                what: "jdk stub native called with a non-long argument".into(),
            }),
        }
    }
    fn float_arg(args: &[Value], i: usize) -> Result<f32, bdj_vm::JavaFault> {
        match args.get(i) {
            Some(Value::Float(v)) => Ok(*v),
            _ => Err(bdj_vm::JavaFault::IncompatibleClassChangeError {
                what: "jdk stub native called with a non-float argument".into(),
            }),
        }
    }
    fn double_arg(args: &[Value], i: usize) -> Result<f64, bdj_vm::JavaFault> {
        match args.get(i) {
            Some(Value::Double(v)) => Ok(*v),
            _ => Err(bdj_vm::JavaFault::IncompatibleClassChangeError {
                what: "jdk stub native called with a non-double argument".into(),
            }),
        }
    }
    fn reg_native(
        machine: &mut Machine,
        class: &'static str,
        name: &'static str,
        desc: &'static str,
        f: impl for<'a> Fn(&[Value], &mut bdj_vm::NativeCtx<'a>) -> Result<Option<Value>, bdj_vm::JavaFault>
            + Send
            + Sync
            + 'static,
    ) {
        machine.register_native(class, name, desc, f);
    }
    reg_native(machine, "java/lang/Integer", "compare", "(II)I", |args, _ctx| {
        let (a, b) = (int_arg(args, 0)?, int_arg(args, 1)?);
        Ok(Some(Value::Int(match a.cmp(&b) { std::cmp::Ordering::Less => -1, std::cmp::Ordering::Equal => 0, std::cmp::Ordering::Greater => 1 })))
    });
    reg_native(machine, "java/lang/Integer", "signum", "(I)I", |args, _ctx| {
        let a = int_arg(args, 0)?;
        Ok(Some(Value::Int(a.signum())))
    });
    reg_native(machine, "java/lang/Integer", "numberOfLeadingZeros", "(I)I", |args, _ctx| {
        let a = int_arg(args, 0)?;
        Ok(Some(Value::Int((a as u32).leading_zeros() as i32)))
    });
    reg_native(machine, "java/lang/Integer", "numberOfTrailingZeros", "(I)I", |args, _ctx| {
        let a = int_arg(args, 0)?;
        let n = if a == 0 { 32 } else { (a as u32).trailing_zeros() as i32 };
        Ok(Some(Value::Int(n)))
    });
    reg_native(machine, "java/lang/Integer", "reverse", "(I)I", |args, _ctx| {
        let a = int_arg(args, 0)?;
        Ok(Some(Value::Int((a as u32).reverse_bits() as i32)))
    });
    reg_native(machine, "java/lang/Integer", "rotateLeft", "(II)I", |args, _ctx| {
        let (a, b) = (int_arg(args, 0)?, int_arg(args, 1)?);
        // JLS: distance is taken mod 32 for int.
        Ok(Some(Value::Int(a.rotate_left((b as u32) & 31))))
    });
    reg_native(machine, "java/lang/Long", "compare", "(JJ)I", |args, _ctx| {
        let (a, b) = (long_arg(args, 0)?, long_arg(args, 1)?);
        Ok(Some(Value::Int(match a.cmp(&b) { std::cmp::Ordering::Less => -1, std::cmp::Ordering::Equal => 0, std::cmp::Ordering::Greater => 1 })))
    });
    reg_native(machine, "java/lang/Float", "floatToRawIntBits", "(F)I", |args, _ctx| {
        let f = float_arg(args, 0)?;
        Ok(Some(Value::Int(f.to_bits() as i32)))
    });
    reg_native(machine, "java/lang/Float", "intBitsToFloat", "(I)F", |args, _ctx| {
        let bits = int_arg(args, 0)? as u32;
        Ok(Some(Value::Float(f32::from_bits(bits))))
    });
    reg_native(machine, "java/lang/Double", "doubleToRawLongBits", "(D)J", |args, _ctx| {
        let d = double_arg(args, 0)?;
        Ok(Some(Value::Long(d.to_bits() as i64)))
    });
}

/// Stub exception classes with the JDK's superclass chain, each with an `<init>()V` that calls
/// the parent's, plus `Serializable`, `Cloneable` and `AutoCloseable`.
pub fn exception_stub_classes() -> Vec<(&'static str, Vec<u8>)> {
    const ACC_INTF: u16 = 0x0200 | 0x0400; // ACC_INTERFACE | ACC_ABSTRACT
    // (class, super, extra access flags, implements)
    let specs: &[(&str, Option<&str>, u16, Option<&str>)] = &[
        ("java/io/Serializable", None, ACC_INTF, None),
        ("java/lang/Cloneable", None, ACC_INTF, None),
        ("java/lang/AutoCloseable", None, ACC_INTF, None),
        ("java/lang/Throwable", Some("java/lang/Object"), 0, Some("java/io/Serializable")),
        ("java/lang/Error", Some("java/lang/Throwable"), 0, None),
        (
            "java/lang/VirtualMachineError",
            Some("java/lang/Error"),
            0x0400,
            None,
        ),
        (
            "java/lang/StackOverflowError",
            Some("java/lang/VirtualMachineError"),
            0,
            None,
        ),
        (
            "java/lang/OutOfMemoryError",
            Some("java/lang/VirtualMachineError"),
            0,
            None,
        ),
        ("java/lang/LinkageError", Some("java/lang/Error"), 0, None),
        (
            "java/lang/ClassFormatError",
            Some("java/lang/LinkageError"),
            0,
            None,
        ),
        ("java/lang/VerifyError", Some("java/lang/LinkageError"), 0, None),
        (
            "java/lang/NoClassDefFoundError",
            Some("java/lang/LinkageError"),
            0,
            None,
        ),
        (
            "java/lang/UnsatisfiedLinkError",
            Some("java/lang/LinkageError"),
            0,
            None,
        ),
        (
            "java/lang/IncompatibleClassChangeError",
            Some("java/lang/LinkageError"),
            0,
            None,
        ),
        (
            "java/lang/InstantiationError",
            Some("java/lang/IncompatibleClassChangeError"),
            0,
            None,
        ),
        (
            "java/lang/NoSuchFieldError",
            Some("java/lang/IncompatibleClassChangeError"),
            0,
            None,
        ),
        (
            "java/lang/NoSuchMethodError",
            Some("java/lang/IncompatibleClassChangeError"),
            0,
            None,
        ),
        (
            "java/lang/IllegalAccessError",
            Some("java/lang/IncompatibleClassChangeError"),
            0,
            None,
        ),
        (
            "java/lang/AbstractMethodError",
            Some("java/lang/IncompatibleClassChangeError"),
            0,
            None,
        ),
        ("java/lang/Exception", Some("java/lang/Throwable"), 0, None),
        (
            "java/lang/RuntimeException",
            Some("java/lang/Exception"),
            0,
            None,
        ),
        (
            "java/lang/IndexOutOfBoundsException",
            Some("java/lang/RuntimeException"),
            0,
            None,
        ),
        (
            "java/lang/ArrayIndexOutOfBoundsException",
            Some("java/lang/IndexOutOfBoundsException"),
            0,
            None,
        ),
        (
            "java/lang/StringIndexOutOfBoundsException",
            Some("java/lang/IndexOutOfBoundsException"),
            0,
            None,
        ),
        (
            "java/lang/ArithmeticException",
            Some("java/lang/RuntimeException"),
            0,
            None,
        ),
        (
            "java/lang/ArrayStoreException",
            Some("java/lang/RuntimeException"),
            0,
            None,
        ),
        (
            "java/lang/NegativeArraySizeException",
            Some("java/lang/RuntimeException"),
            0,
            None,
        ),
        (
            "java/lang/ClassCastException",
            Some("java/lang/RuntimeException"),
            0,
            None,
        ),
        (
            "java/lang/NullPointerException",
            Some("java/lang/RuntimeException"),
            0,
            None,
        ),
    ];
    let mut out = Vec::new();
    for &(name, sup, extra, intf) in specs {
        let mut a = Assembler::new();
        let this_idx = a.class(name);
        let super_idx = sup.map(|s| a.class(s));
        let interfaces: Vec<u16> = match intf {
            Some(i) => vec![a.class(i)],
            None => vec![],
        };
        // javac sets ACC_SUPER (0x0020) on every class.
        let access = 0x0001 | extra | if sup.is_some() { 0x0020 } else { 0 };
        let mut methods = Vec::new();
        let fields = Vec::new();
        if sup.is_some() {
            let n_init = a.utf8("<init>");
            let d_init = a.utf8("()V");
            let super_init = {
                let s = super_idx.expect("class stub has a super");
                let n = a.name_and_type("<init>", "()V");
                a.methodref(s, n)
            };
            let body = vec![0x2a, 0xb7, (super_init >> 8) as u8, (super_init & 0xff) as u8, 0xb1];
            methods.push(Method::java(access, n_init, d_init, 1, 1, body));
        }
        if name == "java/lang/AutoCloseable" {
            let n_close = a.utf8("close");
            let d_close = a.utf8("()V");
            methods.push(Method {
                access: 0x0401, // ACC_PUBLIC | ACC_ABSTRACT
                name_idx: n_close,
                desc_idx: d_close,
                code: None,
            });
        }
        let bytes = a.build_opts(this_idx, super_idx, access, &fields, &methods, &interfaces, 52);
        out.push((name, bytes));
    }
    out
}

/// `boom()V` returns a fault from a native, which must unwind like one raised in Java.
pub fn register_try_natives(machine: &mut Machine) {
    machine.register_native("exec/TryNative", "boom", "()V", |_args, _ctx| {
        Err(bdj_vm::JavaFault::ArithmeticByZero)
    });
}

pub const STRING_ROW_METHODS: &[&str] = &[
    "sConcatChain",
    "sSubstring",
    "sCase",
    "sValueOfInt",
    "sValueOfFloat",
    "sValueOfDouble",
    "sInterned",
    "sGrow",
    "concatProbe",
    "charProbe2",
];

pub fn install_corelib(machine: &mut Machine) {
    machine.add_host_classes(bdj_corelib::classes());
    bdj_corelib::install(machine);
}

pub fn fixture_machine() -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, bytes) in jdk_stub_classes() {
        loader.insert(name, bytes);
    }
    for (name, bytes) in exception_stub_classes() {
        loader.insert(name, bytes);
    }
    // Corelib's natives are not registered here, so tests can count the registered natives.
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    for (name, file) in FIXTURES {
        loader.insert(name, read_fixture(file));
    }
    Machine::new(Box::new(loader))
}

pub const STRING_METHODS: &[&str] = &[
    "sConcatChain",
    "sSubstring",
    "sCase",
    "sValueOfInt",
    "sValueOfFloat",
    "sValueOfDouble",
    "sInterned",
    "sGrow",
];

/// `expected.txt` as key to results. A key repeats only for the class-init rows, whose results
/// are listed in file order.
pub fn expected_table() -> BTreeMap<String, Vec<String>> {
    let text = fs::read_to_string(tests_dir().join("expected.txt"))
        .expect("expected.txt (run tests/fixtures/gen.sh)");
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (key, val) = line
            .split_once(" = ")
            .unwrap_or_else(|| panic!("malformed expected.txt row: {line:?}"));
        map.entry(key.to_string()).or_default().push(val.to_string());
    }
    map
}

pub struct Method {
    pub access: u16,
    pub name_idx: u16,
    pub desc_idx: u16,
    pub code: Option<CodeBody>,
}

pub struct CodeBody {
    pub max_stack: u16,
    pub max_locals: u16,
    pub bytes: Vec<u8>,
    pub exceptions: Vec<(u16, u16, u16, u16)>,
    /// Name index and contents.
    pub attributes: Vec<(u16, Vec<u8>)>,
}

impl Method {
    pub fn java(access: u16, name_idx: u16, desc_idx: u16, max_stack: u16, max_locals: u16, bytes: Vec<u8>) -> Self {
        Method {
            access,
            name_idx,
            desc_idx,
            code: Some(CodeBody {
                max_stack,
                max_locals,
                bytes,
                exceptions: Vec::new(),
                attributes: Vec::new(),
            }),
        }
    }

    pub fn with_code_attribute(mut self, name_idx: u16, contents: Vec<u8>) -> Self {
        self.code
            .as_mut()
            .expect("with_code_attribute on a java (non-native) method")
            .attributes
            .push((name_idx, contents));
        self
    }

    pub fn with_exceptions(mut self, rows: &[(u16, u16, u16, u16)]) -> Self {
        self.code
            .as_mut()
            .expect("with_exceptions on a java (non-native) method")
            .exceptions = rows.to_vec();
        self
    }

    pub fn native(access: u16, name_idx: u16, desc_idx: u16) -> Self {
        Method {
            access,
            name_idx,
            desc_idx,
            code: None,
        }
    }
}

pub struct Field {
    pub access: u16,
    pub name_idx: u16,
    pub desc_idx: u16,
}

pub struct Assembler {
    entries: Vec<Option<Vec<u8>>>,
    utf8s: HashMap<String, u16>,
}

impl Assembler {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            utf8s: HashMap::new(),
        }
    }

    fn add(&mut self, tag: u8, payload: &[u8]) -> u16 {
        let idx = (self.entries.len() + 1) as u16;
        let mut v = Vec::with_capacity(1 + payload.len());
        v.push(tag);
        v.extend_from_slice(payload);
        self.entries.push(Some(v));
        idx
    }

    pub fn utf8(&mut self, s: &str) -> u16 {
        if let Some(&i) = self.utf8s.get(s) {
            return i;
        }
        let mut payload = Vec::with_capacity(2 + s.len());
        payload.extend_from_slice(&(s.len() as u16).to_be_bytes());
        payload.extend_from_slice(s.as_bytes());
        let i = self.add(1, &payload);
        self.utf8s.insert(s.to_string(), i);
        i
    }

    pub fn class(&mut self, name: &str) -> u16 {
        let u = self.utf8(name);
        self.add(7, &u.to_be_bytes())
    }

    pub fn add_string(&mut self, utf8_idx: u16) -> u16 {
        self.add(8, &utf8_idx.to_be_bytes())
    }

    pub fn name_and_type(&mut self, name: &str, desc: &str) -> u16 {
        let n = self.utf8(name);
        let d = self.utf8(desc);
        self.add(12, &[n.to_be_bytes(), d.to_be_bytes()].concat())
    }

    pub fn methodref(&mut self, class_idx: u16, nat_idx: u16) -> u16 {
        self.add(10, &[class_idx.to_be_bytes(), nat_idx.to_be_bytes()].concat())
    }

    pub fn interface_methodref(&mut self, class_idx: u16, nat_idx: u16) -> u16 {
        self.add(11, &[class_idx.to_be_bytes(), nat_idx.to_be_bytes()].concat())
    }

    pub fn fieldref(&mut self, class_idx: u16, nat_idx: u16) -> u16 {
        self.add(9, &[class_idx.to_be_bytes(), nat_idx.to_be_bytes()].concat())
    }

    pub fn integer(&mut self, v: i32) -> u16 {
        self.add(3, &v.to_be_bytes())
    }

    pub fn float(&mut self, bits: f32) -> u16 {
        self.add(4, &bits.to_bits().to_be_bytes())
    }

    pub fn long(&mut self, v: i64) -> u16 {
        let idx = self.add(5, &v.to_be_bytes());
        // A long takes two constant pool slots.
        self.entries.push(None);
        idx
    }

    pub fn double(&mut self, v: f64) -> u16 {
        let idx = self.add(6, &v.to_bits().to_be_bytes());
        // A double takes two constant pool slots.
        self.entries.push(None);
        idx
    }

    fn cp_count(&self) -> u16 {
        (self.entries.len() + 1) as u16
    }

    fn write_cp(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.cp_count().to_be_bytes());
        for e in self.entries.iter().flatten() {
            out.extend_from_slice(e);
        }
    }

    pub fn build(
        &mut self,
        this_idx: u16,
        super_idx: Option<u16>,
        access: u16,
        fields: &[Field],
        methods: &[Method],
    ) -> Vec<u8> {
        self.build_opts(this_idx, super_idx, access, fields, methods, &[], 52)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build_opts(
        &mut self,
        this_idx: u16,
        super_idx: Option<u16>,
        access: u16,
        fields: &[Field],
        methods: &[Method],
        interfaces: &[u16],
        major: u16,
    ) -> Vec<u8> {
        let code_name = self.utf8("Code");
        let mut b = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        b.extend_from_slice(&0u16.to_be_bytes()); // minor
        b.extend_from_slice(&major.to_be_bytes());
        self.write_cp(&mut b);
        b.extend_from_slice(&access.to_be_bytes());
        b.extend_from_slice(&this_idx.to_be_bytes());
        b.extend_from_slice(&super_idx.unwrap_or(0).to_be_bytes());
        b.extend_from_slice(&(interfaces.len() as u16).to_be_bytes());
        for &i in interfaces {
            b.extend_from_slice(&i.to_be_bytes());
        }
        b.extend_from_slice(&(fields.len() as u16).to_be_bytes());
        for f in fields {
            b.extend_from_slice(&f.access.to_be_bytes());
            b.extend_from_slice(&f.name_idx.to_be_bytes());
            b.extend_from_slice(&f.desc_idx.to_be_bytes());
            b.extend_from_slice(&0u16.to_be_bytes()); // attributes_count
        }
        b.extend_from_slice(&(methods.len() as u16).to_be_bytes());
        for m in methods {
            b.extend_from_slice(&m.access.to_be_bytes());
            b.extend_from_slice(&m.name_idx.to_be_bytes());
            b.extend_from_slice(&m.desc_idx.to_be_bytes());
            match &m.code {
                Some(code) => {
                    b.extend_from_slice(&1u16.to_be_bytes()); // attributes_count
                    b.extend_from_slice(&code_name.to_be_bytes());
                    let body_len = 2 + 2 + 4 + code.bytes.len() as u32
                        + 2
                        + 8 * code.exceptions.len() as u32
                        + 2
                        + code.attributes.iter().map(|(_, a)| 6 + a.len() as u32).sum::<u32>();
                    b.extend_from_slice(&(body_len).to_be_bytes());
                    b.extend_from_slice(&code.max_stack.to_be_bytes());
                    b.extend_from_slice(&code.max_locals.to_be_bytes());
                    b.extend_from_slice(&(code.bytes.len() as u32).to_be_bytes());
                    b.extend_from_slice(&code.bytes);
                    b.extend_from_slice(&(code.exceptions.len() as u16).to_be_bytes());
                    for &(start, end, handler, catch) in &code.exceptions {
                        b.extend_from_slice(&start.to_be_bytes());
                        b.extend_from_slice(&end.to_be_bytes());
                        b.extend_from_slice(&handler.to_be_bytes());
                        b.extend_from_slice(&catch.to_be_bytes());
                    }
                    b.extend_from_slice(&(code.attributes.len() as u16).to_be_bytes());
                    for (name, contents) in &code.attributes {
                        b.extend_from_slice(&name.to_be_bytes());
                        b.extend_from_slice(&(contents.len() as u32).to_be_bytes());
                        b.extend_from_slice(contents);
                    }
                }
                None => {
                    b.extend_from_slice(&0u16.to_be_bytes()); // attributes_count
                }
            }
        }
        b.extend_from_slice(&0u16.to_be_bytes()); // class attributes_count
        b
    }
}

pub fn u1(op: u8, v: u8) -> Vec<u8> {
    vec![op, v]
}

pub fn u2(op: u8, v: u16) -> Vec<u8> {
    vec![op, (v >> 8) as u8, (v & 0xff) as u8]
}

pub fn s2(op: u8, v: i16) -> Vec<u8> {
    u2(op, v as u16)
}

pub fn s4(op: u8, v: i32) -> Vec<u8> {
    vec![op, (v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub fn wide_store(op: u8, idx: u16) -> Vec<u8> {
    let mut v = vec![0xc4, op];
    v.extend_from_slice(&idx.to_be_bytes());
    v
}

pub fn wide_ret(idx: u16) -> Vec<u8> {
    let mut v = vec![0xc4, 0xa9];
    v.extend_from_slice(&idx.to_be_bytes());
    v
}

/// Any non-null reference, for an "obj" token in the table.
pub fn dummy_obj(m: &mut Machine) -> Value {
    let class_id = m.class_id("java/lang/Object");
    let obj = bdj_vm::mem::objmodel::alloc_ref_array(m.memory_mut(), class_id, 0, 0)
        .expect("empty array");
    Value::Ref(obj)
}

pub fn int_array(m: &mut Machine, tok: &str) -> Value {
    let inner = tok
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .unwrap_or(tok);
    let items: Vec<i32> = if inner.is_empty() {
        Vec::new()
    } else {
        inner.split(',').map(|s| s.parse().expect("int in array token")).collect()
    };
    let class_id = m.class_id("[I");
    let obj = bdj_vm::mem::objmodel::alloc_prim_array(m.memory_mut(), class_id, items.len() as i32)
        .expect("array alloc");
    for (i, v) in items.iter().enumerate() {
        m.set_prim_word(obj, i as i32, i64::from(*v)).expect("store");
    }
    Value::Ref(obj)
}

/// Run `f` without keeping the references it gets, not even the one it returns.
pub fn unkept<T>(m: &mut Machine, f: impl FnOnce(&mut Machine) -> T) -> T {
    let mut result = None;
    m.local_frame(|m| result = Some(f(m)));
    result.unwrap()
}

pub fn pause(m: &mut Machine) {
    blocked(m, || std::thread::sleep(std::time::Duration::from_millis(1)));
}

pub fn wait_until(m: &mut Machine, mut cond: impl FnMut(&mut Machine) -> bool, limit: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    while !cond(m) {
        if start.elapsed() > limit {
            return false;
        }
        pause(m);
    }
    true
}

/// Wait in `f` as a native would, so that other threads can collect meanwhile.
pub fn blocked<T>(m: &mut Machine, f: impl FnOnce() -> T) -> T {
    m.publish_thread_roots();
    let gate = m.stw_gate();
    let _blocked = gate.begin_block();
    f()
}
