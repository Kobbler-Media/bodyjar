//! `org.dvb.application`: application ids, the database of loaded applications and the events about
//! their state. The database reads the session's context table.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ConstVal, ACCESS_ABSTRACT, ACCESS_FINAL, ACCESS_INTERFACE, ACCESS_NATIVE,
    ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use super::attributes::attributes_of;
use crate::natutil;
use crate::session::Session;

pub const APP_ID: &str = "org/dvb/application/AppID";
pub const APP_PROXY: &str = "org/dvb/application/AppProxy";
pub const APPS_DATABASE: &str = "org/dvb/application/AppsDatabase";
pub const APP_STATE_CHANGE_EVENT: &str = "org/dvb/application/AppStateChangeEvent";
pub const APP_STATE_CHANGE_LISTENER: &str = "org/dvb/application/AppStateChangeEventListener";
pub const APPS_DATABASE_EVENT: &str = "org/dvb/application/AppsDatabaseEvent";
pub const APPS_DATABASE_EVENT_LISTENER: &str = "org/dvb/application/AppsDatabaseEventListener";
pub const APPS_DATABASE_FILTER: &str = "org/dvb/application/AppsDatabaseFilter";

const OBJECT: &str = "java/lang/Object";
const EVENT_LISTENER: &str = "java/util/EventListener";

pub const STARTED: i32 = 0;
pub const DESTROYED: i32 = 1;
pub const NOT_LOADED: i32 = 2;
pub const PAUSED: i32 = 3;
/// `DVBJProxy.LOADED`.
pub const LOADED: i32 = 5;
pub const INVALID: i32 = 8;

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (APP_ID, app_id_bytes()),
        (APP_PROXY, app_proxy_bytes()),
        (APPS_DATABASE, apps_database_bytes()),
        (APP_STATE_CHANGE_EVENT, app_state_change_event_bytes()),
        (
            APP_STATE_CHANGE_LISTENER,
            app_state_change_listener_bytes(),
        ),
        (APPS_DATABASE_EVENT, apps_database_event_bytes()),
        (
            APPS_DATABASE_EVENT_LISTENER,
            apps_database_event_listener_bytes(),
        ),
        (APPS_DATABASE_FILTER, apps_database_filter_bytes()),
    ]
}

pub fn app_id_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "oid", "I");
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "aid", "I");
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(II)V");
    b.method(nat, "getOID", "()I");
    b.method(nat, "getAID", "()I");
    b.method(nat, "toString", "()Ljava/lang/String;");
    b.method(nat, "hashCode", "()I");
    b.method(nat, "equals", "(Ljava/lang/Object;)Z");
    b.build_with_interfaces(APP_ID, Some(OBJECT), ACCESS_PUBLIC, &["java/io/Serializable"])
}

pub fn app_proxy_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, v) in [
        ("STARTED", STARTED),
        ("DESTROYED", DESTROYED),
        ("NOT_LOADED", NOT_LOADED),
        ("PAUSED", PAUSED),
        ("INVALID", INVALID),
    ] {
        b.field_const(
            ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL,
            name,
            "I",
            ConstVal::Int(v),
        );
    }
    for (name, desc) in [
        ("getState", "()I"),
        ("start", "()V"),
        ("start", "([Ljava/lang/String;)V"),
        ("stop", "(Z)V"),
        ("pause", "()V"),
        ("resume", "()V"),
        (
            "addAppStateChangeEventListener",
            "(Lorg/dvb/application/AppStateChangeEventListener;)V",
        ),
        (
            "removeAppStateChangeEventListener",
            "(Lorg/dvb/application/AppStateChangeEventListener;)V",
        ),
    ] {
        b.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, name, desc);
    }
    b.build(APP_PROXY, Some(OBJECT), ACCESS_PUBLIC | ACCESS_INTERFACE)
}

pub fn app_state_change_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "appid", "Lorg/dvb/application/AppID;");
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "fromstate", "I");
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "tostate", "I");
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "hasFailed", "Z");
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Lorg/dvb/application/AppID;IILjava/lang/Object;Z)V");
    b.method(nat, "getAppID", "()Lorg/dvb/application/AppID;");
    b.method(nat, "getFromState", "()I");
    b.method(nat, "getToState", "()I");
    b.method(nat, "hasFailed", "()Z");
    b.build(APP_STATE_CHANGE_EVENT, Some("java/util/EventObject"), ACCESS_PUBLIC)
}

pub fn app_state_change_listener_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "stateChange",
        "(Lorg/dvb/application/AppStateChangeEvent;)V",
    );
    b.build_with_interfaces(
        APP_STATE_CHANGE_LISTENER,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[EVENT_LISTENER],
    )
}

pub fn apps_database_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "appid", "Lorg/dvb/application/AppID;");
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "id", "I");
    for (name, v) in [
        ("NEW_DATABASE", 0),
        ("APP_CHANGED", 1),
        ("APP_ADDED", 2),
        ("APP_DELETED", 3),
    ] {
        b.field_const(
            ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL,
            name,
            "I",
            ConstVal::Int(v),
        );
    }
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(ILorg/dvb/application/AppID;Ljava/lang/Object;)V");
    b.method(nat, "getAppID", "()Lorg/dvb/application/AppID;");
    b.method(nat, "getEventId", "()I");
    b.build(APPS_DATABASE_EVENT, Some("java/util/EventObject"), ACCESS_PUBLIC)
}

pub fn apps_database_event_listener_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for name in ["newDatabase", "entryAdded", "entryRemoved", "entryChanged"] {
        b.method(
            ACCESS_PUBLIC | ACCESS_ABSTRACT,
            name,
            "(Lorg/dvb/application/AppsDatabaseEvent;)V",
        );
    }
    b.build_with_interfaces(
        APPS_DATABASE_EVENT_LISTENER,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[EVENT_LISTENER],
    )
}

pub fn apps_database_filter_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let mut init = crate::codegen::Body::new();
    init.aload_0();
    let obj_init = b.methodref(OBJECT, "<init>", "()V");
    init.invokespecial(obj_init);
    init.ret();
    b.method_with_code(
        ACCESS_PUBLIC,
        "<init>",
        "()V",
        init.build(1, 1),
    );
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "accept",
        "(Lorg/dvb/application/AppID;)Z",
    );
    b.build(APPS_DATABASE_FILTER, Some(OBJECT), ACCESS_PUBLIC)
}

pub fn apps_database_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "()V");
    b.method(nat_static, "getAppsDatabase", "()Lorg/dvb/application/AppsDatabase;");
    b.method(nat, "size", "()I");
    b.method(
        nat,
        "getAppIDs",
        "(Lorg/dvb/application/AppsDatabaseFilter;)Ljava/util/Enumeration;",
    );
    b.method(
        nat,
        "getAppAttributes",
        "(Lorg/dvb/application/AppsDatabaseFilter;)Ljava/util/Enumeration;",
    );
    b.method(nat, "getAppAttributes", "(Lorg/dvb/application/AppID;)Lorg/dvb/application/AppAttributes;");
    b.method(nat, "getAppProxy", "(Lorg/dvb/application/AppID;)Lorg/dvb/application/AppProxy;");
    b.method(
        nat,
        "addListener",
        "(Lorg/dvb/application/AppsDatabaseEventListener;)V",
    );
    b.method(
        nat,
        "removeListener",
        "(Lorg/dvb/application/AppsDatabaseEventListener;)V",
    );
    b.build(APPS_DATABASE, Some(OBJECT), ACCESS_PUBLIC)
}

pub fn mint_app_id(machine: &mut Machine, oid: u32, aid: u32) -> Result<JRef, JavaFault> {
    let id = natutil::alloc(machine, APP_ID)?;
    natutil::fset(machine, id, "oid", "I", Value::Int(oid as i32))?;
    natutil::fset(machine, id, "aid", "I", Value::Int(aid as i32))?;
    Ok(id)
}

fn app_id_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppID.<init>")?;
    natutil::fset(
        ctx.machine(),
        this,
        "oid",
        "I",
        Value::Int(natutil::int_arg(args, 1)),
    )?;
    natutil::fset(
        ctx.machine(),
        this,
        "aid",
        "I",
        Value::Int(natutil::int_arg(args, 2)),
    )?;
    Ok(None)
}

fn app_id_get_oid(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppID.getOID")?;
    let oid = natutil::fget_i32(ctx.machine(), this, "oid")?;
    Ok(Some(Value::Int(oid)))
}
fn app_id_get_aid(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppID.getAID")?;
    let aid = natutil::fget_i32(ctx.machine(), this, "aid")?;
    Ok(Some(Value::Int(aid)))
}

/// Both numbers as one hexadecimal value, as in libbluray.
fn app_id_to_string(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppID.toString")?;
    let oid = natutil::fget_i32(ctx.machine(), this, "oid")?;
    let aid = natutil::fget_i32(ctx.machine(), this, "aid")?;
    let combined = ((oid as i64) << 16) + (aid as i64);
    let s = ctx.intern_string(&format!("{combined:x}"))?;
    Ok(Some(Value::Ref(s)))
}

fn app_id_hash_code(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppID.hashCode")?;
    let oid = natutil::fget_i32(ctx.machine(), this, "oid")?;
    let aid = natutil::fget_i32(ctx.machine(), this, "aid")?;
    let result = 31i32.wrapping_mul(31i32.wrapping_mul(1).wrapping_add(aid)).wrapping_add(oid);
    Ok(Some(Value::Int(result)))
}

fn app_id_equals(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppID.equals")?;
    let other = natutil::ref_arg(args, 1);
    if other.is_null() {
        return Ok(Some(Value::Int(0)));
    }
    let type_name = ctx.machine().runtime_type_name(other)?;
    if type_name != APP_ID {
        return Ok(Some(Value::Int(0)));
    }
    let oid = natutil::fget_i32(ctx.machine(), this, "oid")?;
    let aid = natutil::fget_i32(ctx.machine(), this, "aid")?;
    let o_oid = natutil::fget_i32(ctx.machine(), other, "oid")?;
    let o_aid = natutil::fget_i32(ctx.machine(), other, "aid")?;
    Ok(Some(Value::Int((oid == o_oid && aid == o_aid) as i32)))
}

fn state_change_event_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppStateChangeEvent.<init>")?;
    let source = natutil::ref_arg(args, 4);
    natutil::set_source(ctx.machine(), this, source)?;
    natutil::fset(
        ctx.machine(),
        this,
        "appid",
        "Lorg/dvb/application/AppID;",
        Value::Ref(natutil::ref_arg(args, 1)),
    )?;
    natutil::fset(
        ctx.machine(),
        this,
        "fromstate",
        "I",
        Value::Int(natutil::int_arg(args, 2)),
    )?;
    natutil::fset(
        ctx.machine(),
        this,
        "tostate",
        "I",
        Value::Int(natutil::int_arg(args, 3)),
    )?;
    natutil::fset(
        ctx.machine(),
        this,
        "hasFailed",
        "Z",
        Value::Int(natutil::int_arg(args, 5)),
    )?;
    Ok(None)
}

fn sce_get_appid(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppStateChangeEvent.getAppID")?;
    let id = natutil::fget_ref(ctx.machine(), this, "appid")?;
    Ok(Some(Value::Ref(id)))
}
fn sce_get_from(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppStateChangeEvent.getFromState")?;
    let v = natutil::fget_i32(ctx.machine(), this, "fromstate")?;
    Ok(Some(Value::Int(v)))
}
fn sce_get_to(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppStateChangeEvent.getToState")?;
    let v = natutil::fget_i32(ctx.machine(), this, "tostate")?;
    Ok(Some(Value::Int(v)))
}
fn sce_has_failed(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppStateChangeEvent.hasFailed")?;
    let v = natutil::fget_bool(ctx.machine(), this, "hasFailed")?;
    Ok(Some(Value::Int(v)))
}

fn apps_database_event_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppsDatabaseEvent.<init>")?;
    let source = natutil::ref_arg(args, 3);
    natutil::set_source(ctx.machine(), this, source)?;
    natutil::fset(
        ctx.machine(),
        this,
        "id",
        "I",
        Value::Int(natutil::int_arg(args, 1)),
    )?;
    natutil::fset(
        ctx.machine(),
        this,
        "appid",
        "Lorg/dvb/application/AppID;",
        Value::Ref(natutil::ref_arg(args, 2)),
    )?;
    Ok(None)
}

fn ade_get_appid(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppsDatabaseEvent.getAppID")?;
    let id = natutil::fget_ref(ctx.machine(), this, "appid")?;
    Ok(Some(Value::Ref(id)))
}
fn ade_get_id(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AppsDatabaseEvent.getEventId")?;
    let v = natutil::fget_i32(ctx.machine(), this, "id")?;
    Ok(Some(Value::Int(v)))
}

/// The session's one database object, made on first use.
fn apps_db_instance(ctx: &mut NativeCtx<'_>, s: &Session) -> Result<JRef, JavaFault> {
    if let Some(db) = s.apps_db() {
        return Ok(db);
    }
    let db = natutil::alloc(ctx.machine(), APPS_DATABASE)?;
    s.set_apps_db(ctx.machine(), db);
    Ok(db)
}

fn apps_db_init(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(None)
}
fn apps_db_get(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let db = apps_db_instance(ctx, s)?;
    Ok(Some(Value::Ref(db)))
}

/// The id and proxy of every loaded application, as `(oid, aid, proxy)`.
fn registry_rows(s: &Session) -> Vec<(i32, i32, JRef)> {
    s.load_order()
        .iter()
        .filter_map(|ctx| {
            let rec = s.context(*ctx)?;
            let proxy = rec.proxy?;
            Some((rec.oid as i32, rec.aid as i32, proxy))
        })
        .collect()
}

fn apps_db_size(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Int(registry_rows(s).len() as i32)))
}

/// Whether the application's own `accept` takes an id; a null filter takes all.
fn filter_accepts(
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
    filter: JRef,
    appid: JRef,
) -> Result<bool, JavaFault> {
    if filter.is_null() {
        return Ok(true);
    }
    match ctx.call_method(
        filter,
        "accept",
        "(Lorg/dvb/application/AppID;)Z",
        &[Value::Ref(appid)],
    ) {
        Ok(Value::Int(1)) => Ok(true),
        Ok(_) => Ok(false),
        Err(e) => Err(e),
    }
}

fn apps_db_get_app_ids(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let filter = natutil::ref_arg(args, 1);
    let mut ids: Vec<JRef> = Vec::new();
    for (oid, aid, _) in registry_rows(s) {
        let id = mint_app_id(ctx.machine(), oid as u32, aid as u32)?;
        if filter_accepts(ctx, s, filter, id)? {
            ids.push(id);
        }
    }
    let vector = mint_vector(ctx.machine(), &ids)?;
    let enum_obj = ctx.call_method(
        vector,
        "elements",
        "()Ljava/util/Enumeration;",
        &[],
    )?;
    Ok(Some(enum_obj))
}

/// A `java.util.Vector` made by setting its fields, which must match the `Vector` class in corelib.
fn mint_vector(machine: &mut Machine, items: &[JRef]) -> Result<JRef, JavaFault> {
    let vector = natutil::alloc(machine, "java/util/Vector")?;
    let arr_cls = machine.class_id("[Ljava/lang/Object;");
    let elem_cls = machine.class_id("java/lang/Object");
    let data = bdj_vm::mem::objmodel::alloc_ref_array(
        machine.memory_mut(),
        arr_cls,
        elem_cls,
        items.len() as i32,
    )
    .map_err(bdj_vm::objects::heap_fault)?;
    for (i, item) in items.iter().enumerate() {
        machine.set_ref_slot(data, i as u32, *item)?;
    }
    natutil::fset(machine, vector, "elementData", "[Ljava/lang/Object;", Value::Ref(data))?;
    natutil::fset(
        machine,
        vector,
        "elementCount",
        "I",
        Value::Int(items.len() as i32),
    )?;
    Ok(vector)
}

fn apps_db_get_app_attributes(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let filter = natutil::ref_arg(args, 1);
    let mut found = Vec::new();
    for (oid, aid, _) in registry_rows(s) {
        let id = mint_app_id(ctx.machine(), oid as u32, aid as u32)?;
        if !filter_accepts(ctx, s, filter, id)? {
            continue;
        }
        let entry = attributes_of(ctx, s.app_table(), id)?;
        if !entry.is_null() {
            found.push(entry);
        }
    }
    let vector = mint_vector(ctx.machine(), &found)?;
    ctx.call_method(vector, "elements", "()Ljava/util/Enumeration;", &[]).map(Some)
}

fn apps_db_get_attributes_by_id(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let id = natutil::ref_arg(args, 1);
    if id.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    Ok(Some(Value::Ref(attributes_of(ctx, s.app_table(), id)?)))
}

fn apps_db_get_app_proxy(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let key = natutil::ref_arg(args, 1);
    if key.is_null() {
        return Ok(Some(Value::Ref(JRef::NULL)));
    }
    let type_name = ctx.machine().runtime_type_name(key)?;
    if type_name != APP_ID {
        return Err(JavaFault::ClassCastException {
            from: Some(type_name.replace('/', ".")),
            to: APP_ID.replace('/', "."),
        });
    }
    let oid = natutil::fget_i32(ctx.machine(), key, "oid")?;
    let aid = natutil::fget_i32(ctx.machine(), key, "aid")?;
    for (r_oid, r_aid, proxy) in registry_rows(s) {
        if r_oid == oid && r_aid == aid {
            return Ok(Some(Value::Ref(proxy)));
        }
    }
    Ok(Some(Value::Ref(JRef::NULL)))
}

fn apps_db_add_listener(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let listener = natutil::ref_arg(args, 1);
    if listener.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    s.add_apps_db_listener(ctx.machine(), listener);
    Ok(None)
}
fn apps_db_remove_listener(
    args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    s.remove_apps_db_listener(natutil::ref_arg(args, 1));
    Ok(None)
}

/// The event telling listeners the whole database was replaced; `None`
/// while no app has asked for the database.
pub(crate) fn mint_new_database_event(
    machine: &mut Machine,
    session: &Session,
) -> Result<Option<JRef>, JavaFault> {
    let Some(db) = session.apps_db() else {
        return Ok(None);
    };
    let event = natutil::alloc(machine, APPS_DATABASE_EVENT)?;
    natutil::set_source(machine, event, db)?;
    Ok(Some(event))
}

/// `source` is the application's proxy.
pub fn mint_state_change_event(
    machine: &mut Machine,
    appid: JRef,
    from: i32,
    to: i32,
    source: JRef,
    has_failed: bool,
) -> Result<JRef, JavaFault> {
    let event = natutil::alloc(machine, APP_STATE_CHANGE_EVENT)?;
    natutil::set_source(machine, event, source)?;
    natutil::fset(machine, event, "appid", "Lorg/dvb/application/AppID;", Value::Ref(appid))?;
    natutil::fset(machine, event, "fromstate", "I", Value::Int(from))?;
    natutil::fset(machine, event, "tostate", "I", Value::Int(to))?;
    natutil::fset(
        machine,
        event,
        "hasFailed",
        "Z",
        Value::Int(has_failed as i32),
    )?;
    Ok(event)
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        macro_rules! reg {
            ($class:expr, $name:expr, $desc:expr, $body:expr) => {{
                let s = Arc::clone(&s);
                let body = $body;
                reg.register($class, $name, $desc, move |args, ctx| body(args, ctx, &s));
            }};
        }
        reg!(APP_ID, "<init>", "(II)V", app_id_init);
        reg!(APP_ID, "getOID", "()I", app_id_get_oid);
        reg!(APP_ID, "getAID", "()I", app_id_get_aid);
        reg!(APP_ID, "toString", "()Ljava/lang/String;", app_id_to_string);
        reg!(APP_ID, "hashCode", "()I", app_id_hash_code);
        reg!(APP_ID, "equals", "(Ljava/lang/Object;)Z", app_id_equals);
        reg!(
            APP_STATE_CHANGE_EVENT,
            "<init>",
            "(Lorg/dvb/application/AppID;IILjava/lang/Object;Z)V",
            state_change_event_init
        );
        reg!(APP_STATE_CHANGE_EVENT, "getAppID", "()Lorg/dvb/application/AppID;", sce_get_appid);
        reg!(APP_STATE_CHANGE_EVENT, "getFromState", "()I", sce_get_from);
        reg!(APP_STATE_CHANGE_EVENT, "getToState", "()I", sce_get_to);
        reg!(APP_STATE_CHANGE_EVENT, "hasFailed", "()Z", sce_has_failed);
        reg!(
            APPS_DATABASE_EVENT,
            "<init>",
            "(ILorg/dvb/application/AppID;Ljava/lang/Object;)V",
            apps_database_event_init
        );
        reg!(APPS_DATABASE_EVENT, "getAppID", "()Lorg/dvb/application/AppID;", ade_get_appid);
        reg!(APPS_DATABASE_EVENT, "getEventId", "()I", ade_get_id);
        reg!(APPS_DATABASE, "<init>", "()V", apps_db_init);
        reg!(
            APPS_DATABASE,
            "getAppsDatabase",
            "()Lorg/dvb/application/AppsDatabase;",
            apps_db_get
        );
        reg!(APPS_DATABASE, "size", "()I", apps_db_size);
        reg!(
            APPS_DATABASE,
            "getAppIDs",
            "(Lorg/dvb/application/AppsDatabaseFilter;)Ljava/util/Enumeration;",
            apps_db_get_app_ids
        );
        reg!(
            APPS_DATABASE,
            "getAppAttributes",
            "(Lorg/dvb/application/AppsDatabaseFilter;)Ljava/util/Enumeration;",
            apps_db_get_app_attributes
        );
        reg!(
            APPS_DATABASE,
            "getAppAttributes",
            "(Lorg/dvb/application/AppID;)Lorg/dvb/application/AppAttributes;",
            apps_db_get_attributes_by_id
        );
        reg!(
            APPS_DATABASE,
            "getAppProxy",
            "(Lorg/dvb/application/AppID;)Lorg/dvb/application/AppProxy;",
            apps_db_get_app_proxy
        );
        reg!(
            APPS_DATABASE,
            "addListener",
            "(Lorg/dvb/application/AppsDatabaseEventListener;)V",
            apps_db_add_listener
        );
        reg!(
            APPS_DATABASE,
            "removeListener",
            "(Lorg/dvb/application/AppsDatabaseEventListener;)V",
            apps_db_remove_listener
        );
    });
}