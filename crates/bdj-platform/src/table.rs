//! Declarative class tables: one table drives both the emitted classfile and its natives.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ConstVal, ACCESS_ABSTRACT, ACCESS_FINAL, ACCESS_INTERFACE, ACCESS_NATIVE,
    ACCESS_PROTECTED, ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::session::Session;

const ACC_SUPER: u16 = 0x0020;

pub type Ret = Result<Option<Value>, JavaFault>;
pub type Body = fn(&[Value], &mut NativeCtx<'_>, &Session) -> Ret;
pub type Clinit = fn(&mut NativeCtx<'_>) -> Result<(), JavaFault>;

#[derive(Clone, Copy)]
pub enum Init {
    None,
    Int(i32),
    Float(f32),
    Long(i64),
    Str(&'static str),
}

#[derive(Clone, Copy)]
pub struct Field {
    access: u16,
    name: &'static str,
    desc: &'static str,
    init: Init,
}

impl Field {
    /// The value of an `int` constant whose name starts with `prefix`.
    pub fn int_constant(&self, prefix: &str) -> Option<i32> {
        match self.init {
            Init::Int(v) if self.name.starts_with(prefix) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Method {
    access: u16,
    name: &'static str,
    desc: &'static str,
    body: Option<Body>,
}

/// Members whose bodies are static methods of a class written in Java (`java/src`).
///
/// The method takes the receiver first; a constructor's body is `init`.
pub struct Delegates {
    /// The class holding the bodies.
    pub helper: &'static str,
    /// Access flags, name and descriptor.
    pub members: &'static [(u16, &'static str, &'static str)],
}

/// Members several unrelated classes declare.
pub struct Mixin {
    pub fields: &'static [Field],
    pub methods: &'static [Method],
}

pub struct ClassDef {
    pub name: &'static str,
    superclass: &'static str,
    interfaces: &'static [&'static str],
    access: u16,
    fields: &'static [Field],
    methods: &'static [Method],
    mixins: &'static [&'static Mixin],
    delegates: &'static [&'static Delegates],
    clinit: Option<Clinit>,
}

impl ClassDef {
    pub const fn class(name: &'static str, superclass: &'static str) -> ClassDef {
        ClassDef {
            name,
            superclass,
            interfaces: &[],
            access: ACCESS_PUBLIC | ACC_SUPER,
            fields: &[],
            methods: &[],
            mixins: &[],
            delegates: &[],
            clinit: None,
        }
    }

    pub const fn abstract_class(name: &'static str, superclass: &'static str) -> ClassDef {
        let mut c = ClassDef::class(name, superclass);
        c.access |= ACCESS_ABSTRACT;
        c
    }

    pub const fn interface(name: &'static str) -> ClassDef {
        let mut c = ClassDef::class(name, "java/lang/Object");
        c.access = ACCESS_PUBLIC | ACCESS_INTERFACE | ACCESS_ABSTRACT;
        c
    }

    pub const fn implements(mut self, interfaces: &'static [&'static str]) -> ClassDef {
        self.interfaces = interfaces;
        self
    }

    pub const fn fields(mut self, fields: &'static [Field]) -> ClassDef {
        self.fields = fields;
        self
    }

    pub const fn methods(mut self, methods: &'static [Method]) -> ClassDef {
        self.methods = methods;
        self
    }

    /// Shared members, declared by this class in addition to its own.
    pub const fn with(mut self, mixins: &'static [&'static Mixin]) -> ClassDef {
        self.mixins = mixins;
        self
    }

    /// Members written in Java.
    pub const fn delegates(mut self, delegates: &'static [&'static Delegates]) -> ClassDef {
        self.delegates = delegates;
        self
    }

    fn all_fields(&self) -> impl Iterator<Item = &'static Field> {
        self.fields.iter().chain(self.mixins.iter().flat_map(|m| m.fields.iter()))
    }

    fn all_methods(&self) -> impl Iterator<Item = &'static Method> {
        self.methods.iter().chain(self.mixins.iter().flat_map(|m| m.methods.iter()))
    }

    pub const fn clinit(mut self, clinit: Clinit) -> ClassDef {
        self.clinit = Some(clinit);
        self
    }

    fn bytes(&self) -> Vec<u8> {
        let mut b = ClassBuilder::new();
        for f in self.all_fields() {
            match f.init {
                Init::None => b.field(f.access, f.name, f.desc),
                Init::Int(v) => b.field_const(f.access, f.name, f.desc, ConstVal::Int(v)),
                Init::Float(v) => b.field_const(f.access, f.name, f.desc, ConstVal::Float(v)),
                Init::Long(v) => b.field_const(f.access, f.name, f.desc, ConstVal::Long(v)),
                Init::Str(v) => b.field_const(f.access, f.name, f.desc, ConstVal::Str(v)),
            }
        }
        for m in self.all_methods() {
            b.method(m.access, m.name, m.desc);
        }
        for d in self.delegates {
            for (access, name, desc) in d.members {
                b.delegate(*access, self.name, name, desc, d.helper);
            }
        }
        b.build_with_interfaces(self.name, Some(self.superclass), self.access, self.interfaces)
    }
}

/// A public native method.
pub const fn m(name: &'static str, desc: &'static str, body: Body) -> Method {
    Method { access: ACCESS_PUBLIC | ACCESS_NATIVE, name, desc, body: Some(body) }
}

/// A protected native method.
pub const fn prot(name: &'static str, desc: &'static str, body: Body) -> Method {
    Method { access: ACCESS_PROTECTED | ACCESS_NATIVE, name, desc, body: Some(body) }
}

/// A native method only the class's package, and so its Java helper, sees.
pub const fn pkg(name: &'static str, desc: &'static str, body: Body) -> Method {
    Method { access: ACCESS_NATIVE, name, desc, body: Some(body) }
}

/// The static form of [`pkg`].
pub const fn pkg_stat(name: &'static str, desc: &'static str, body: Body) -> Method {
    Method { access: ACCESS_STATIC | ACCESS_NATIVE, name, desc, body: Some(body) }
}

/// A public static native method.
pub const fn stat(name: &'static str, desc: &'static str, body: Body) -> Method {
    Method { access: ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE, name, desc, body: Some(body) }
}

/// A protected static native method.
pub const fn prot_stat(name: &'static str, desc: &'static str, body: Body) -> Method {
    Method { access: ACCESS_PROTECTED | ACCESS_STATIC | ACCESS_NATIVE, name, desc, body: Some(body) }
}

/// A public abstract method.
pub const fn abst(name: &'static str, desc: &'static str) -> Method {
    Method { access: ACCESS_PUBLIC | ACCESS_ABSTRACT, name, desc, body: None }
}

/// An instance field only the class's package, and so its Java helper, sees.
pub const fn field(name: &'static str, desc: &'static str) -> Field {
    Field { access: 0, name, desc, init: Init::None }
}

pub const fn pub_field(name: &'static str, desc: &'static str) -> Field {
    Field { access: ACCESS_PUBLIC, name, desc, init: Init::None }
}

pub const fn prot_field(name: &'static str, desc: &'static str) -> Field {
    Field { access: ACCESS_PROTECTED, name, desc, init: Init::None }
}

pub const fn prot_stat_field(name: &'static str, desc: &'static str) -> Field {
    Field { access: ACCESS_PROTECTED | ACCESS_STATIC, name, desc, init: Init::None }
}

/// A `public static final int`.
pub const fn int(name: &'static str, value: i32) -> Field {
    Field { access: CONST, name, desc: "I", init: Init::Int(value) }
}

/// A `public static final float`.
pub const fn float(name: &'static str, value: f32) -> Field {
    Field { access: CONST, name, desc: "F", init: Init::Float(value) }
}

/// A `public static final long`.
pub const fn long(name: &'static str, value: i64) -> Field {
    Field { access: CONST, name, desc: "J", init: Init::Long(value) }
}

/// A `public static final String`.
pub const fn string(name: &'static str, value: &'static str) -> Field {
    Field { access: CONST, name, desc: "Ljava/lang/String;", init: Init::Str(value) }
}

/// A `public static final char`.
pub const fn char(name: &'static str, value: u16) -> Field {
    Field { access: CONST, name, desc: "C", init: Init::Int(value as i32) }
}

/// A `public static final byte`.
pub const fn byte(name: &'static str, value: i32) -> Field {
    Field { access: CONST, name, desc: "B", init: Init::Int(value) }
}

/// A `public static final` field the static initialiser fills.
pub const fn constant(name: &'static str, desc: &'static str) -> Field {
    Field { access: CONST, name, desc, init: Init::None }
}

const CONST: u16 = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL;

pub fn classes(tables: &[&[ClassDef]]) -> Vec<(&'static str, Vec<u8>)> {
    tables.iter().flat_map(|t| t.iter()).map(|c| (c.name, c.bytes())).collect()
}

pub fn register(machine: &mut Machine, session: &Arc<Session>, tables: &[&'static [ClassDef]]) {
    for class in tables.iter().flat_map(|t| t.iter()) {
        machine.with_natives(|r| {
            for method in class.all_methods() {
                if let Some(body) = method.body {
                    let s = Arc::clone(session);
                    r.register(class.name, method.name, method.desc, move |args, ctx| {
                        body(args, ctx, &s)
                    });
                }
            }
        });
        if let Some(clinit) = class.clinit {
            machine.add_native_clinit(class.name, Arc::new(clinit));
        }
    }
}

/// A default constructor or an empty hook.
pub fn nop(_: &[Value], _: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Ok(None)
}

pub fn null(_: &[Value], _: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Ok(Some(Value::Ref(bdj_vm::mem::JRef::NULL)))
}

pub fn zero(_: &[Value], _: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Ok(Some(Value::Int(0)))
}

pub fn one(_: &[Value], _: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Ok(Some(Value::Int(1)))
}
