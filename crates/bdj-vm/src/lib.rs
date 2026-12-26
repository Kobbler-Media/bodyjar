//! A Java bytecode interpreter for BD-J: class loading and linking, the interpreter, a collected
//! heap, threads and monitors. Native methods are Rust closures registered with a [`Machine`].
//!
//! # Example
//!
//! ```
//! use bdj_vm::{Machine, MapClassLoader, Value};
//!
//! // Registering a native is a closure over (class, name, descriptor);
//! // without a loaded class, invoking it is a clean Java fault.
//! let mut machine = Machine::new(Box::new(MapClassLoader::new()));
//! machine.register_native(
//!     "demo/Native",
//!     "addII",
//!     "(II)I",
//!     |args, _ctx| {
//!         let a = match &args[0] { Value::Int(i) => *i, _ => unreachable!() };
//!         let b = match &args[1] { Value::Int(i) => *i, _ => unreachable!() };
//!         Ok(Some(Value::Int(a.wrapping_add(b))))
//!     },
//! );
//! let err = machine
//!     .invoke_static("demo/Native", "addII", "(II)I", &[Value::Int(1), Value::Int(2)])
//!     .expect_err("class not found");
//! assert!(format!("{err}").contains("NoClassDefFoundError"));
//! ```
// Modules that need `unsafe` allow it themselves.
#![deny(unsafe_code)]

pub mod decoder;
pub mod error;
mod fast;
pub mod finalization;
pub mod frame;
mod id_map;
pub mod interp;
pub mod leaf;
mod local_frame;
pub mod lookup;
pub mod mem;
pub mod monitor;
pub mod native;
pub mod objects;
pub mod resolve;
pub mod statics;
pub mod thread;
pub mod timer;
pub mod trace;
pub mod values;
pub mod verify;
pub mod vfs;

pub use error::{JavaFault, StackElement, Thrown, Trap, VmError};
pub use frame::Frame;
pub use interp::{register_demo_natives, Machine};
pub use local_frame::{Carried, HostFrame};
pub use native::{NativeCtx, NativeFn, NativeRegistry};
pub use resolve::{ClassLoader, InitRecord, InitState, MapClassLoader, parse_type};
pub use values::Value;
pub use vfs::{MemoryVfs, OutputSink, Vfs, VfsError};

/// Compile-time checks that what threads share is `Send + Sync`.
const _: () = {
    #[allow(clippy::needless_return)]
    fn _shared_core_is_send_sync() {
        fn assert<T: Send + Sync>() {}
        assert::<std::sync::Arc<resolve::ClassEntry>>();
        assert::<std::sync::Arc<resolve::MethodData>>();
        assert::<std::sync::Arc<resolve::CodeData>>();
        assert::<std::sync::Arc<objects::InstanceLayout>>();
        assert::<std::sync::Arc<objects::VTable>>();
        assert::<
            std::collections::HashMap<String, std::sync::Arc<resolve::ClassEntry>>,
        >();
        assert::<NativeRegistry>();
        assert::<std::collections::HashMap<String, native::ClinitHook>>();
        assert::<Box<dyn ClassLoader>>();
        assert::<std::sync::Arc<dyn ClassLoader>>();
        assert::<std::sync::Arc<std::sync::Mutex<interp::Shared>>>();
        assert::<std::sync::Arc<thread::StwGate>>();
        assert::<
            id_map::IdMap<u64, Vec<mem::JRef>>,
        >();
        assert::<bdj_classfile::ClassFile>();
        // What a new Java thread's host thread is given.
        fn assert_send<T: Send>() {}
        assert_send::<mem::MemoryCore>();
        assert_send::<interp::ForkParts>();
        assert_send::<std::sync::Arc<thread::ThreadRecord>>();
        assert::<std::sync::Arc<thread::ThreadTable>>();
    }
};