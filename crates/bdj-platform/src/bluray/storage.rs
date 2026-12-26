//! `org.bluray.storage`: the storage roots and their reported capacity. The files themselves are
//! served by [`crate::bluray::vfs::PlatformVfs`].

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ACCESS_ABSTRACT, ACCESS_FINAL, ACCESS_INTERFACE, ACCESS_NATIVE,
    ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, JavaFault, Value};

use crate::bluray::vfs::{resolve_store_path, LOCAL_ROOT, PERSISTENT_ROOT};
use crate::session::Session;
use crate::natutil;

pub const STORAGE_MANAGER: &str = "org/bluray/storage/StorageManager";
pub const DATA_AREA_INFO: &str = "org/bluray/storage/DataAreaInfo";
pub const BINDING_UNIT_DATA_AREA_INFO: &str = "org/bluray/storage/BindingunitDataAreaInfo";
pub const PERSISTENT_DATA_AREA_INFO: &str = "org/bluray/storage/PersistentDataAreaInfo";

/// The machine property with the root of the local store; [`LOCAL_ROOT`] when it is not set.
pub const LOCAL_ROOT_PROPERTY: &str = "bodyjar.local.root";
/// libbluray's property for the root of the persistent store.
pub const PERSISTENT_ROOT_PROPERTY: &str = "dvb.persistent.root";
/// libbluray's property for the binding-unit data area.
pub const BINDING_UNIT_ROOT_PROPERTY: &str = "bluray.bindingunit.root";
/// The machine property that turns off persistent storage. It is separate from the disc policy so
/// that deriving a new policy cannot turn the store back on.
pub const NO_PERSISTENT_STORAGE_PROPERTY: &str = "bodyjar.noPersistentStorage";

const OBJECT: &str = "java/lang/Object";

/// The capacity libbluray reports for both areas.
const AREA_BYTES: i64 = 1_024_000;

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (STORAGE_MANAGER, storage_manager_bytes()),
        (DATA_AREA_INFO, data_area_info_bytes()),
        (BINDING_UNIT_DATA_AREA_INFO, binding_unit_data_area_info_bytes()),
        (PERSISTENT_DATA_AREA_INFO, persistent_data_area_info_bytes()),
    ]
}

pub fn storage_manager_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL | ACCESS_NATIVE;
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat_static, "getInstance", "()Lorg/bluray/storage/StorageManager;");
    // These two are not in the Blu-ray API or libbluray.
    b.method(nat_static, "getLocalStoragePath", "()Ljava/lang/String;");
    b.method(nat_static, "getPersistentStoragePath", "()Ljava/lang/String;");
    b.method(
        nat,
        "getBindingunitDataAreaInfo",
        "()Lorg/bluray/storage/DataAreaInfo;",
    );
    b.method(
        nat,
        "getPersistentDataAreaInfo",
        "()Lorg/bluray/storage/DataAreaInfo;",
    );
    b.build(STORAGE_MANAGER, Some(OBJECT), ACCESS_PUBLIC)
}

pub fn data_area_info_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let m = ACCESS_PUBLIC | ACCESS_ABSTRACT;
    b.method(m, "getFreeSpace", "()J");
    b.method(m, "getTotalSpace", "()J");
    b.build(DATA_AREA_INFO, Some(OBJECT), ACCESS_PUBLIC | ACCESS_INTERFACE)
}

fn data_area_info_impl_bytes(name: &str) -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let obj_init = b.methodref(OBJECT, "<init>", "()V");
    let mut init = crate::codegen::Body::new();
    init.aload_0().invokespecial(obj_init).ret();
    b.method_with_code(ACCESS_PUBLIC, "<init>", "()V", init.build(1, 1));
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "getFreeSpace", "()J");
    b.method(nat, "getTotalSpace", "()J");
    b.build_with_interfaces(name, Some(OBJECT), ACCESS_PUBLIC, &[DATA_AREA_INFO])
}

pub fn binding_unit_data_area_info_bytes() -> Vec<u8> {
    data_area_info_impl_bytes(BINDING_UNIT_DATA_AREA_INFO)
}

pub fn persistent_data_area_info_bytes() -> Vec<u8> {
    data_area_info_impl_bytes(PERSISTENT_DATA_AREA_INFO)
}

fn configured_root(ctx: &mut NativeCtx<'_>, property: &str, default: &str) -> String {
    ctx.get_property(property)
        .unwrap_or_else(|| default.to_string())
}

fn persistent_disabled(ctx: &mut NativeCtx<'_>, session: &Session) -> bool {
    let flag = ctx.get_property(NO_PERSISTENT_STORAGE_PROPERTY);
    let flag_set = flag.as_deref().is_some_and(|value| {
        value.eq_ignore_ascii_case("YES")
            || value.eq_ignore_ascii_case("TRUE")
            || value == "1"
    });
    flag_set
        || session
            .disc_policy()
            .map(|policy| !policy.persistent_store)
            .unwrap_or(false)
}

/// Refuse access when persistent storage is off, by the property or by the disc policy.
fn check_persistent_storage(
    ctx: &mut NativeCtx<'_>,
    session: &Session,
    root: &str,
) -> Result<(), JavaFault> {
    if persistent_disabled(ctx, session) {
        session.log(
            "warn",
            crate::permissions::PERMISSION_LOGGER,
            &format!("storage gate denied: {root}"),
        );
        return Err(JavaFault::SecurityException {
            what: crate::policy::storage_denial_message(root),
        });
    }
    crate::policy::check_storage_root(session, PERSISTENT_ROOT)
}

/// `org.dvb.io.persistent.File.resolveName` with the configured root and the check for disabled
/// storage.
fn resolve_configured_name(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    session: &Session,
) -> Result<Option<Value>, JavaFault> {
    let name = natutil::string_arg(ctx.machine(), args.first())?;
    let Some(name) = name else {
        return Err(JavaFault::NullPointerException);
    };
    let root = configured_root(ctx, PERSISTENT_ROOT_PROPERTY, PERSISTENT_ROOT);
    check_persistent_storage(ctx, session, &root)?;
    let absolute = resolve_store_path(&root, &name)?;
    let object = ctx.intern_string(&absolute)?;
    Ok(Some(Value::Ref(object)))
}

fn register_configured_persistent_file(machine: &mut Machine, session: Arc<Session>) {
    machine.with_natives(move |reg| {
        reg.register(
            crate::dvb::io::PERSISTENT_FILE,
            "resolveName",
            "(Ljava/lang/String;)Ljava/lang/String;",
            move |args, ctx| resolve_configured_name(args, ctx, &session),
        );
    });
}

fn alloc(ctx: &mut NativeCtx<'_>, class: &str) -> Result<Value, JavaFault> {
    let entry = ctx.load_class(class)?;
    let layout = ctx.instance_layout(&entry)?;
    let obj = ctx.machine().alloc_instance_obj(&entry, &layout)?;
    Ok(Value::Ref(obj))
}

/// A new object each time; it has no fields.
fn get_instance(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    alloc(ctx, STORAGE_MANAGER).map(Some)
}

fn get_local_storage_path(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let root = configured_root(ctx, LOCAL_ROOT_PROPERTY, LOCAL_ROOT);
    // The policy knows the store by its default root, not by the configured one.
    crate::policy::check_storage_root(s, LOCAL_ROOT)?;
    let root = ctx.intern_string(&root)?;
    Ok(Some(Value::Ref(root)))
}

fn get_persistent_storage_path(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let root = configured_root(ctx, PERSISTENT_ROOT_PROPERTY, PERSISTENT_ROOT);
    check_persistent_storage(ctx, s, &root)?;
    let root = ctx.intern_string(&root)?;
    Ok(Some(Value::Ref(root)))
}

fn binding_unit_data_area_info(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    alloc(ctx, BINDING_UNIT_DATA_AREA_INFO).map(Some)
}

fn persistent_data_area_info(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    alloc(ctx, PERSISTENT_DATA_AREA_INFO).map(Some)
}

fn get_free_space(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Long(AREA_BYTES)))
}

fn get_total_space(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Long(AREA_BYTES)))
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        macro_rules! reg {
            ($class:expr, $name:expr, $desc:expr, $body:expr) => {{
                let s = Arc::clone(&s);
                let body = $body;
                reg.register($class, $name, $desc, move |args, ctx| {
                    body(args, ctx, &s)
                });
            }};
        }
        reg!(STORAGE_MANAGER, "getInstance", "()Lorg/bluray/storage/StorageManager;", get_instance);
        reg!(STORAGE_MANAGER, "getLocalStoragePath", "()Ljava/lang/String;", get_local_storage_path);
        reg!(STORAGE_MANAGER, "getPersistentStoragePath", "()Ljava/lang/String;", get_persistent_storage_path);
        reg!(STORAGE_MANAGER, "getBindingunitDataAreaInfo", "()Lorg/bluray/storage/DataAreaInfo;", binding_unit_data_area_info);
        reg!(STORAGE_MANAGER, "getPersistentDataAreaInfo", "()Lorg/bluray/storage/DataAreaInfo;", persistent_data_area_info);
        for class in [BINDING_UNIT_DATA_AREA_INFO, PERSISTENT_DATA_AREA_INFO] {
            reg!(class, "getFreeSpace", "()J", get_free_space);
            reg!(class, "getTotalSpace", "()J", get_total_space);
        }
    });
    // Replaces the native `dvb::io` registered, so the DVB family must be registered first.
    register_configured_persistent_file(machine, session);
}
