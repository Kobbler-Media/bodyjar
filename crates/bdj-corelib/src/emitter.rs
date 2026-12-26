//! Writes `.class` files for the natively built classes, at runtime, so the build needs no `javac`.

use std::collections::HashMap;

/// Java 8.
const MAJOR: u16 = 52;

#[derive(Clone)]
struct FieldEntry {
    access: u16,
    name: String,
    desc: String,
    cval: Option<ConstVal>,
}

/// The value of a `static final` constant (JVMS 4.7.2).
#[derive(Clone)]
pub enum ConstVal {
    /// An `int`, `boolean`, `char`, `byte` or `short` constant.
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Str(&'static str),
}

/// One row of a method's exception table (JVMS 4.7.3).
#[derive(Clone, Copy, Debug)]
pub struct ExceptionRow {
    pub start_pc: u16,
    /// End of the protected range, exclusive.
    pub end_pc: u16,
    pub handler_pc: u16,
    /// Pool index of the caught class; 0 catches everything.
    pub catch_type: u16,
}

/// A method body. The pool indexes in its bytecode must come from the same [`ClassBuilder`].
#[derive(Clone)]
pub struct CodeBody {
    pub bytes: Vec<u8>,
    pub max_stack: u16,
    /// The local variable slots, `this` included.
    pub max_locals: u16,
    pub exceptions: Vec<ExceptionRow>,
}

impl CodeBody {
    pub fn new(bytes: Vec<u8>, max_stack: u16, max_locals: u16) -> CodeBody {
        CodeBody {
            bytes,
            max_stack,
            max_locals,
            exceptions: Vec::new(),
        }
    }

    pub fn with_exception(mut self, start_pc: u16, end_pc: u16, handler_pc: u16, catch_type: u16) -> CodeBody {
        self.exceptions.push(ExceptionRow {
            start_pc,
            end_pc,
            handler_pc,
            catch_type,
        });
        self
    }
}

#[derive(Clone)]
struct MethodEntry {
    access: u16,
    name: String,
    desc: String,
    code: Option<CodeBody>,
}

pub const ACCESS_PUBLIC: u16 = 0x0001;
pub const ACCESS_FINAL: u16 = 0x0010;
pub const ACCESS_PRIVATE: u16 = 0x0002;
pub const ACCESS_PROTECTED: u16 = 0x0004;
pub const ACCESS_NATIVE: u16 = 0x0100;

pub const ACCESS_STATIC: u16 = 0x0008;
pub const ACCESS_INTERFACE: u16 = 0x0200;
pub const ACCESS_ABSTRACT: u16 = 0x0400;

/// `long` and `double` take two pool slots, everything else one (JVMS 4.4.5).
struct PoolEntry {
    bytes: Vec<u8>,
    slots: u16,
}

/// Collects the pool entries, fields and methods of one class, then writes its file with
/// [`ClassBuilder::build`].
#[derive(Default)]
pub struct ClassBuilder {
    entries: Vec<PoolEntry>,
    utf8s: HashMap<String, u16>,
    fields: Vec<FieldEntry>,
    methods: Vec<MethodEntry>,
}

impl ClassBuilder {
    pub fn new() -> ClassBuilder {
        ClassBuilder::default()
    }

    fn slot_count(&self) -> u16 {
        self.entries.iter().map(|e| e.slots).sum()
    }

    /// Returns the entry's index; the first is 1.
    fn add(&mut self, tag: u8, payload: &[u8]) -> u16 {
        let idx = self.slot_count() + 1;
        let mut v = Vec::with_capacity(1 + payload.len());
        v.push(tag);
        v.extend_from_slice(payload);
        self.entries.push(PoolEntry { bytes: v, slots: 1 });
        idx
    }

    /// For `long` and `double`; returns the index of the first slot.
    fn add_two_slot(&mut self, tag: u8, payload: &[u8]) -> u16 {
        let idx = self.slot_count() + 1;
        let mut v = Vec::with_capacity(1 + payload.len());
        v.push(tag);
        v.extend_from_slice(payload);
        self.entries.push(PoolEntry { bytes: v, slots: 2 });
        idx
    }

    fn const_val(&mut self, value: &ConstVal) -> u16 {
        match value {
            ConstVal::Int(i) => self.add(3, &i.to_be_bytes()),
            ConstVal::Long(l) => self.add_two_slot(5, &l.to_be_bytes()),
            ConstVal::Float(f) => self.add(4, &f.to_bits().to_be_bytes()),
            ConstVal::Double(d) => self.add_two_slot(6, &d.to_bits().to_be_bytes()),
            ConstVal::Str(s) => self.string(s),
        }
    }

    fn utf8(&mut self, s: &str) -> u16 {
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

    pub fn field(&mut self, access: u16, name: &str, desc: &str) {
        self.fields.push(FieldEntry {
            access,
            name: name.to_string(),
            desc: desc.to_string(),
            cval: None,
        });
    }

    /// Declare a field with a `ConstantValue`, which the VM stores when it loads the class.
    pub fn field_const(&mut self, access: u16, name: &str, desc: &str, value: ConstVal) {
        self.fields.push(FieldEntry {
            access,
            name: name.to_string(),
            desc: desc.to_string(),
            cval: Some(value),
        });
    }

    pub fn method(&mut self, access: u16, name: &str, desc: &str) {
        self.methods.push(MethodEntry {
            access,
            name: name.to_string(),
            desc: desc.to_string(),
            code: None,
        });
    }

    pub fn method_with_code(&mut self, access: u16, name: &str, desc: &str, code: CodeBody) {
        self.methods.push(MethodEntry {
            access,
            name: name.to_string(),
            desc: desc.to_string(),
            code: Some(code),
        });
    }

    /// Declare a method whose body hands its arguments, receiver first, to the static `helper.name`
    /// and returns what it returns. A constructor maps to the helper's `init`.
    pub fn delegate(&mut self, access: u16, class: &str, name: &str, desc: &str, helper: &str) {
        let (params, ret) = desc[1..].split_once(')').expect("a method descriptor");
        let mut code = Vec::new();
        let mut slot = 0u8;
        let receiver = if access & ACCESS_STATIC == 0 {
            code.extend_from_slice(&[0x19, 0]);
            slot = 1;
            format!("L{class};")
        } else {
            String::new()
        };
        let mut rest = params;
        while !rest.is_empty() {
            let dims = rest.len() - rest.trim_start_matches('[').len();
            let base = rest.as_bytes()[dims];
            let len = dims + if base == b'L' { rest[dims..].find(';').expect("a class name") + 1 } else { 1 };
            let (load, width) = match (dims, base) {
                (0, b'J') => (0x16, 2),
                (0, b'F') => (0x17, 1),
                (0, b'D') => (0x18, 2),
                (0, b'Z' | b'B' | b'C' | b'S' | b'I') => (0x15, 1),
                _ => (0x19, 1),
            };
            code.extend_from_slice(&[load, slot]);
            slot += width;
            rest = &rest[len..];
        }
        let target = if name == "<init>" { "init" } else { name };
        let callee = self.methodref(helper, target, &format!("({receiver}{params}){ret}"));
        code.push(0xb8);
        code.extend_from_slice(&callee.to_be_bytes());
        code.push(match ret.as_bytes()[0] {
            b'V' => 0xb1,
            b'J' => 0xad,
            b'F' => 0xae,
            b'D' => 0xaf,
            b'L' | b'[' => 0xb0,
            _ => 0xac,
        });
        let slots = u16::from(slot);
        self.method_with_code(access, name, desc, CodeBody::new(code, slots.max(2), slots));
    }

    /// The index of a `NameAndType` entry.
    pub fn name_and_type(&mut self, name: &str, desc: &str) -> u16 {
        let n = self.utf8(name);
        let d = self.utf8(desc);
        let mut payload = Vec::with_capacity(4);
        payload.extend_from_slice(&n.to_be_bytes());
        payload.extend_from_slice(&d.to_be_bytes());
        self.add(12, &payload)
    }

    /// The index of a `Fieldref` entry.
    pub fn fieldref(&mut self, class: &str, name: &str, desc: &str) -> u16 {
        let c = self.class(class);
        let nt = self.name_and_type(name, desc);
        let mut payload = Vec::with_capacity(4);
        payload.extend_from_slice(&c.to_be_bytes());
        payload.extend_from_slice(&nt.to_be_bytes());
        self.add(9, &payload)
    }

    /// The index of an `InterfaceMethodref` entry.
    pub fn interface_methodref(&mut self, class: &str, name: &str, desc: &str) -> u16 {
        let c = self.class(class);
        let nt = self.name_and_type(name, desc);
        let mut payload = Vec::with_capacity(4);
        payload.extend_from_slice(&c.to_be_bytes());
        payload.extend_from_slice(&nt.to_be_bytes());
        self.add(11, &payload)
    }

    /// `super_name` is None only for `java/lang/Object`.
    pub fn build(&mut self, this: &str, super_name: Option<&str>, access: u16) -> Vec<u8> {
        self.build_with_interfaces(this, super_name, access, &[])
    }

    /// [`ClassBuilder::build`] with interfaces. An interface's own superclass is `java/lang/Object`
    /// (JVMS 4.1), and `interfaces` are the ones it extends.
    pub fn build_with_interfaces(
        &mut self,
        this: &str,
        super_name: Option<&str>,
        access: u16,
        interfaces: &[&str],
    ) -> Vec<u8> {
        // Every pool entry must exist before the pool is written below.
        let this_idx = self.class(this);
        let super_idx = super_name.map_or(0, |s| self.class(s));
        let ifaces: Vec<u16> = interfaces.iter().map(|s| self.class(s)).collect();
        let fields = self.fields.clone();
        let methods = self.methods.clone();
        let field_ids: Vec<(u16, u16, u16, Option<u16>)> = fields
            .iter()
            .map(|f| {
                let n = self.utf8(&f.name);
                let d = self.utf8(&f.desc);
                let c = f.cval.as_ref().map(|cv| self.const_val(cv));
                (f.access, n, d, c)
            })
            .collect();
        let method_ids: Vec<(u16, u16, u16, Option<CodeBody>)> = methods
            .iter()
            .map(|m| {
                let n = self.utf8(&m.name);
                let d = self.utf8(&m.desc);
                (m.access, n, d, m.code.clone())
            })
            .collect();
        let cv_name = self.utf8("ConstantValue");
        // Added only when used, so a class of natives has no spare entry.
        let code_name = if methods.iter().any(|m| m.code.is_some()) {
            self.utf8("Code")
        } else {
            0
        };

        let mut b = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        b.extend_from_slice(&0u16.to_be_bytes()); // minor
        b.extend_from_slice(&MAJOR.to_be_bytes());
        // Constant pool: count includes the reserved slot 0.
        b.extend_from_slice(&(self.slot_count() + 1).to_be_bytes());
        for e in &self.entries {
            b.extend_from_slice(&e.bytes);
        }
        b.extend_from_slice(&access.to_be_bytes());
        b.extend_from_slice(&this_idx.to_be_bytes());
        b.extend_from_slice(&super_idx.to_be_bytes());
        b.extend_from_slice(&(ifaces.len() as u16).to_be_bytes());
        for i in &ifaces {
            b.extend_from_slice(&i.to_be_bytes());
        }
        b.extend_from_slice(&(field_ids.len() as u16).to_be_bytes());
        for (acc, n, d, cval) in &field_ids {
            b.extend_from_slice(&acc.to_be_bytes());
            b.extend_from_slice(&n.to_be_bytes());
            b.extend_from_slice(&d.to_be_bytes());
            match cval {
                Some(cidx) => {
                    b.extend_from_slice(&1u16.to_be_bytes()); // attributes_count
                    b.extend_from_slice(&cv_name.to_be_bytes());
                    b.extend_from_slice(&2u32.to_be_bytes()); // attribute_length
                    b.extend_from_slice(&cidx.to_be_bytes()); // constantvalue_index
                }
                None => b.extend_from_slice(&0u16.to_be_bytes()), // attributes_count
            }
        }
        b.extend_from_slice(&(method_ids.len() as u16).to_be_bytes());
        for (acc, n, d, code) in &method_ids {
            b.extend_from_slice(&acc.to_be_bytes());
            b.extend_from_slice(&n.to_be_bytes());
            b.extend_from_slice(&d.to_be_bytes());
            match code {
                Some(code) => {
                    b.extend_from_slice(&1u16.to_be_bytes()); // attributes_count
                    b.extend_from_slice(&code_name.to_be_bytes());
                    let body_len =
                        2 + 2 + 4 + code.bytes.len() as u32 + 2 + 2 + code.exceptions.len() as u32 * 8;
                    b.extend_from_slice(&body_len.to_be_bytes());
                    b.extend_from_slice(&code.max_stack.to_be_bytes());
                    b.extend_from_slice(&code.max_locals.to_be_bytes());
                    b.extend_from_slice(&(code.bytes.len() as u32).to_be_bytes());
                    b.extend_from_slice(&code.bytes);
                    b.extend_from_slice(&(code.exceptions.len() as u16).to_be_bytes());
                    for r in &code.exceptions {
                        b.extend_from_slice(&r.start_pc.to_be_bytes());
                        b.extend_from_slice(&r.end_pc.to_be_bytes());
                        b.extend_from_slice(&r.handler_pc.to_be_bytes());
                        b.extend_from_slice(&r.catch_type.to_be_bytes());
                    }
                    b.extend_from_slice(&0u16.to_be_bytes()); // attributes_count
                }
                None => b.extend_from_slice(&0u16.to_be_bytes()),
            }
        }
        b.extend_from_slice(&0u16.to_be_bytes()); // class attributes_count
        b
    }

    /// The index of a `Class` entry for an internal name.
    pub fn class(&mut self, name: &str) -> u16 {
        let u = self.utf8(name);
        self.add(7, &u.to_be_bytes())
    }

    /// The index of a `Methodref` entry.
    pub fn methodref(&mut self, class: &str, name: &str, desc: &str) -> u16 {
        let c = self.class(class);
        let nt = self.name_and_type(name, desc);
        let mut payload = Vec::with_capacity(4);
        payload.extend_from_slice(&c.to_be_bytes());
        payload.extend_from_slice(&nt.to_be_bytes());
        self.add(10, &payload)
    }

    /// The index of a `String` entry, for `ldc`.
    pub fn string(&mut self, s: &str) -> u16 {
        let u = self.utf8(s);
        self.add(8, &u.to_be_bytes())
    }

    /// The index of an `Integer` entry, for `ldc`.
    pub fn integer(&mut self, v: i32) -> u16 {
        self.add(3, &v.to_be_bytes())
    }

    /// The index of a `Long` entry, for `ldc2_w`.
    pub fn long_const(&mut self, v: i64) -> u16 {
        self.add_two_slot(5, &v.to_be_bytes())
    }

    /// The index of a `Float` entry, for `ldc`.
    pub fn float_const(&mut self, v: f32) -> u16 {
        self.add(4, &v.to_bits().to_be_bytes())
    }
}