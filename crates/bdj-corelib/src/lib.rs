//! The core library: the `java.lang`, `java.io`, `java.util`, `java.net`, `java.rmi` and
//! `java.security` classes a BD-J disc links against.
//!
//! - Classes with many natives are assembled at runtime by [`emitter`]; their bodies are Rust
//!   closures in the [`NativeRegistry`].
//! - Other classes are Java, in `java/src`, and checked in compiled (`java/gen.sh`), so building
//!   needs no `javac`. An assembled class can forward members to a compiled helper (`delegates`).
//!
//! # Example
//!
//! ```
//! use bdj_vm::{MapClassLoader, Machine};
//!
//! // The core classes win over the host's; every other name falls through.
//! let mut host = MapClassLoader::new();
//! host.insert("app/Main", /* bytes */ vec![]);
//! let loader = bdj_corelib::wrap(Box::new(host));
//! let mut machine = Machine::new(loader);
//! bdj_corelib::install(&mut machine);
//! assert!(bdj_corelib::classes()
//!     .iter()
//!     .any(|(name, _)| *name == "java/lang/String"));
//! ```
#![forbid(unsafe_code)]

mod arrays;
mod bigint;
mod bridges;
mod buckets;
mod builder_edit;
mod collections;
pub mod emitter;
pub mod floatfmt;
pub mod case;
mod character;
mod charset;
mod class;
mod class_ops;
mod class_ref;
mod compiled;
mod date;
mod delegates;
mod digest;
pub mod floatparse;
mod hash_set;
mod hashtable;
mod hierarchy;
mod io;
mod leaves;
mod maps;
pub mod loader;
mod math;
mod members;
mod object;
mod properties;
pub mod raise;
mod random;
mod reflect;
mod reflect_array;
mod refs;
mod serial;
mod sorting;
mod string;
mod string_bytes;
mod string_ops;
mod stringbuilder;
mod synthesis;
mod system;
mod thread;
pub mod timer;
mod text;
mod unicode;
pub mod throwable;
mod wrapper;
mod zip;

use std::collections::HashMap;
use std::sync::Arc;

use bdj_vm::native::{NativeCtx, NativeRegistry};
use bdj_vm::{ClassLoader, JavaFault, Machine, Value};

/// Every core class, as `(internal name, classfile)`, for a host that does not use [`wrap`].
pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = vec![
        (object::OBJECT, object::class_bytes()),
        ("java/lang/String", string::class_bytes()),
        ("java/lang/Class", class::class_bytes()),
    ];
    out.extend(stringbuilder::class_bytes());
    out.extend(throwable::class_bytes());
    out.push(("java/lang/System", system::class_bytes()));
    out.extend(wrapper::class_bytes());
    out.extend(collections::class_bytes());
    out.extend(maps::class_bytes());
    out.extend(hashtable::class_bytes());
    out.extend([hash_set::class_bytes(), sorting::class_bytes(), date::class_bytes()]);
    out.push(("java/util/Arrays", arrays::class_bytes()));
    out.push(("java/lang/Character", character::class_bytes()));
    out.extend(math::CLASSES.map(|class| (class, math::class_bytes(class))));
    out.extend(thread::class_bytes());
    out.extend(timer::class_bytes());
    out.extend(compiled::CLASSES.iter().map(|(name, bytes)| (*name, bytes.to_vec())));
    out
}

/// Register every native on `machine`, and the hooks that fill the static fields built in Rust when
/// their class initializes. Call it once, before running any code.
pub fn install(machine: &mut Machine) {
    machine.with_natives(install_into);
    thread::dispatch_uncaught(machine);
    for (class, primitive) in wrapper::PRIMITIVE_TYPES {
        machine.add_native_clinit(
            class,
            Arc::new(|ctx| {
                if *class == wrapper::BOOLEAN {
                    wrapper::boolean_singletons(ctx)?;
                }
                let ty = ctx.class_object(primitive)?;
                ctx.set_static(class, "TYPE", "Ljava/lang/Class;", Value::Ref(ty))
            }),
        );
    }
    machine.add_native_clinit(
        system::CLASS,
        Arc::new(|ctx| {
            io::system_console_hook(ctx)?;
            copy_statics(ctx, "java/lang/SystemExt", system::CLASS, &[("in", "Ljava/io/InputStream;")])
        }),
    );
    machine.add_native_clinit(
        string::CLASS,
        Arc::new(|ctx| {
            let order = &[("CASE_INSENSITIVE_ORDER", "Ljava/util/Comparator;")];
            copy_statics(ctx, "java/lang/StringExt", string::CLASS, order)
        }),
    );
    machine.add_native_clinit(
        sorting::COLLECTIONS,
        Arc::new(|ctx| {
            let from = "java/util/CollectionsExt";
            copy_statics(ctx, from, sorting::COLLECTIONS, sorting::COLLECTIONS_STATICS)
        }),
    );
}

fn copy_statics(
    ctx: &mut NativeCtx<'_>,
    from: &str,
    to: &str,
    fields: &[(&str, &str)],
) -> Result<(), JavaFault> {
    ctx.ensure_class_initialized(from)?;
    for (name, desc) in fields {
        let value = ctx.get_static(from, name, desc)?;
        ctx.set_static(to, name, desc, value)?;
    }
    Ok(())
}

/// Register the natives alone, for a host that keeps its own registry. Static fields that
/// [`install`] fills, such as `Integer.TYPE`, stay unset.
pub fn install_into(reg: &mut NativeRegistry) {
    object::register(reg);
    string::register(reg);
    stringbuilder::register(reg);
    class::register(reg);
    throwable::register(reg);
    system::register(reg);
    wrapper::register(reg);
    character::register(reg);
    for class in math::CLASSES {
        math::register(reg, class);
    }
    collections::register(reg);
    maps::register(reg);
    hashtable::register(reg);
    hash_set::register(reg);
    sorting::register(reg);
    date::register(reg);
    properties::register(reg);
    reflect::register(reg);
    reflect_array::register(reg);
    refs::register(reg);
    serial::register(reg);
    synthesis::register(reg);
    arrays::register(reg);
    bridges::register(reg);
    io::register(reg);
    digest::register(reg);
    bigint::register(reg);
    random::register(reg);
    text::register(reg);
    zip::register(reg);
    loader::register(reg);
    thread::register(reg);
    timer::register(reg);
    leaves::register(reg);
}

/// A loader that serves the core classes, `java/lang/Object` included, ahead of `host`'s.
pub fn wrap(host: Box<dyn ClassLoader>) -> Box<dyn ClassLoader> {
    Box::new(CoreLoader { core: classes().into_iter().collect(), host })
}

/// [`wrap`], [`Machine::new`] and [`install`] in one step.
pub fn new_machine(host: Box<dyn ClassLoader>) -> Machine {
    let mut machine = Machine::new(wrap(host));
    install(&mut machine);
    machine
}

struct CoreLoader {
    core: HashMap<&'static str, Vec<u8>>,
    host: Box<dyn ClassLoader>,
}

impl ClassLoader for CoreLoader {
    fn find_class(&self, name: &str) -> Option<Vec<u8>> {
        self.core.get(name).cloned().or_else(|| self.host.find_class(name))
    }
}