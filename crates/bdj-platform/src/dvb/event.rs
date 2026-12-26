//! `org.dvb.event`: user events, key repositories and the `EventManager` that routes keys.
//! Repository contents and registrations are kept in the `Session`, not in Java fields.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ConstVal, ACCESS_ABSTRACT, ACCESS_FINAL, ACCESS_INTERFACE, ACCESS_NATIVE,
    ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use crate::davic;
use crate::gui::GuiState;
use crate::natutil;
use crate::pointer::mouse;
use crate::session::{Session, UeItem, UeKey};
use crate::app::context::{enqueue, Queue};

pub const USER_EVENT: &str = "org/dvb/event/UserEvent";
pub const USER_EVENT_LISTENER: &str = "org/dvb/event/UserEventListener";
/// `org/dvb/event/EventManager`.
pub const EVENT_MANAGER: &str = "org/dvb/event/EventManager";
pub const USER_EVENT_AVAILABLE_EVENT: &str = "org/dvb/event/UserEventAvailableEvent";
pub const USER_EVENT_UNAVAILABLE_EVENT: &str = "org/dvb/event/UserEventUnavailableEvent";
/// libbluray has it in `org.bluray.media`.
pub const UO_MASKED_EVENT: &str = "org/dvb/event/UOMaskedEvent";
/// The queued call of a user event listener.
const USER_EVENT_CALLBACK: &str = "org/bodyjar/UserEventCallback";

const OBJECT: &str = "java/lang/Object";
const EVENT_LISTENER: &str = "java/util/EventListener";

pub const UEF_KEY_EVENT: i32 = 1;
pub const KEY_PRESSED: i32 = 401;
pub const KEY_RELEASED: i32 = 402;
pub const KEY_TYPED: i32 = 400;
/// The other digits follow.
pub const VK_0: i32 = 48;
pub const VK_LEFT: i32 = 37;
pub const VK_UP: i32 = 38;
pub const VK_RIGHT: i32 = 39;
pub const VK_DOWN: i32 = 40;
pub const VK_ENTER: i32 = 10;
/// `HRcEvent.VK_POPUP_MENU` of `org.bluray.ui.event`.
pub const VK_POPUP_MENU: i32 = 461;
/// `BD_VK_MOUSE_ACTIVATE`: the mouse button, not a key.
const VK_MOUSE_ACTIVATE: i32 = 17;
/// `HRcEvent.VK_COLORED_KEY_0`; the other three follow.
pub const VK_COLORED_KEY_0: i32 = 403;

/// The AWT key code for a libbluray `bd_vk_key_e` code, or `None` for one that is not a key.
pub fn vk_from_param(raw: i32) -> Option<i32> {
    match raw {
        0..=9 => Some(VK_0 + raw),
        11 => Some(VK_POPUP_MENU),
        12 => Some(VK_UP),
        13 => Some(VK_DOWN),
        14 => Some(VK_LEFT),
        15 => Some(VK_RIGHT),
        16 => Some(VK_ENTER),
        403..=406 => Some(VK_COLORED_KEY_0 + (raw - VK_COLORED_KEY_0)),
        _ => None,
    }
}

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (USER_EVENT, user_event_bytes()),
        (USER_EVENT_LISTENER, user_event_listener_bytes()),
        (EVENT_MANAGER, event_manager_bytes()),
        (
            USER_EVENT_AVAILABLE_EVENT,
            user_event_available_event_bytes(),
        ),
        (
            USER_EVENT_UNAVAILABLE_EVENT,
            user_event_unavailable_event_bytes(),
        ),
        (UO_MASKED_EVENT, uo_masked_event_bytes()),
    ]
}

pub fn user_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for name in ["family", "type", "code", "modifiers"] {
        b.field(bdj_corelib::emitter::ACCESS_PRIVATE, name, "I");
    }
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "when", "J");
    b.field_const(
        ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL,
        "UEF_KEY_EVENT",
        "I",
        ConstVal::Int(UEF_KEY_EVENT),
    );
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Ljava/lang/Object;IIIIJ)V");
    b.method(nat, "<init>", "(Ljava/lang/Object;ICJ)V");
    for (name, desc) in [
        ("getFamily", "()I"),
        ("getType", "()I"),
        ("getCode", "()I"),
        ("getKeyChar", "()C"),
        ("getModifiers", "()I"),
        ("isShiftDown", "()Z"),
        ("isControlDown", "()Z"),
        ("isMetaDown", "()Z"),
        ("isAltDown", "()Z"),
        ("getWhen", "()J"),
    ] {
        b.method(nat, name, desc);
    }
    b.build(USER_EVENT, Some("java/util/EventObject"), ACCESS_PUBLIC)
}

pub fn user_event_listener_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "userEventReceived",
        "(Lorg/dvb/event/UserEvent;)V",
    );
    b.build_with_interfaces(
        USER_EVENT_LISTENER,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[EVENT_LISTENER],
    )
}


pub fn event_manager_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "()V");
    b.method(nat_static, "getInstance", "()Lorg/dvb/event/EventManager;");
    b.method(nat_static, "shutdown", "()V");
    b.method(
        nat,
        "addUserEventListener",
        "(Lorg/dvb/event/UserEventListener;Lorg/davic/resources/ResourceClient;Lorg/dvb/event/UserEventRepository;)Z",
    );
    b.method(
        nat,
        "addUserEventListener",
        "(Lorg/dvb/event/UserEventListener;Lorg/dvb/event/UserEventRepository;)V",
    );
    b.method(nat, "removeUserEventListener", "(Lorg/dvb/event/UserEventListener;)V");
    b.method(
        nat,
        "addExclusiveAccessToAWTEvent",
        "(Lorg/davic/resources/ResourceClient;Lorg/dvb/event/UserEventRepository;)Z",
    );
    b.method(
        nat,
        "removeExclusiveAccessToAWTEvent",
        "(Lorg/davic/resources/ResourceClient;)V",
    );
    b.method(
        nat,
        "addResourceStatusEventListener",
        "(Lorg/davic/resources/ResourceStatusListener;)V",
    );
    b.method(
        nat,
        "removeResourceStatusEventListener",
        "(Lorg/davic/resources/ResourceStatusListener;)V",
    );
    b.method(nat, "receiveKeyEvent", "(III)V");
    b.method(nat, "receiveKeyEventN", "(III)Z");
    b.build_with_interfaces(
        EVENT_MANAGER,
        Some(OBJECT),
        ACCESS_PUBLIC,
        &[davic::RESOURCE_SERVER],
    )
}

pub fn user_event_available_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_NATIVE,
        "<init>",
        "(Ljava/lang/Object;)V",
    );
    b.build(USER_EVENT_AVAILABLE_EVENT, Some(davic::RESOURCE_STATUS_EVENT), ACCESS_PUBLIC)
}

pub fn user_event_unavailable_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_NATIVE,
        "<init>",
        "(Ljava/lang/Object;)V",
    );
    b.build(
        USER_EVENT_UNAVAILABLE_EVENT,
        Some(davic::RESOURCE_STATUS_EVENT),
        ACCESS_PUBLIC,
    )
}

pub fn uo_masked_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(bdj_corelib::emitter::ACCESS_PRIVATE, "position", "I");
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Ljava/lang/Object;I)V");
    b.method(nat, "getUOMaskPosition", "()I");
    b.build(UO_MASKED_EVENT, Some("java/util/EventObject"), ACCESS_PUBLIC)
}

fn mint_user_event(
    machine: &mut Machine,
    source: JRef,
    family: i32,
    type_: i32,
    code: i32,
    modifiers: i32,
    when: i64,
) -> Result<JRef, JavaFault> {
    let ue = natutil::alloc(machine, USER_EVENT)?;
    natutil::set_source(machine, ue, source)?;
    natutil::fset(machine, ue, "family", "I", Value::Int(family))?;
    natutil::fset(machine, ue, "type", "I", Value::Int(type_))?;
    natutil::fset(machine, ue, "code", "I", Value::Int(code))?;
    natutil::fset(machine, ue, "modifiers", "I", Value::Int(modifiers))?;
    natutil::fset(machine, ue, "when", "J", Value::Long(when))?;
    Ok(ue)
}

fn user_event_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "UserEvent.<init>")?;
    let source = natutil::ref_arg(args, 1);
    natutil::set_source(ctx.machine(), this, source)?;
    natutil::fset(ctx.machine(), this, "family", "I", Value::Int(natutil::int_arg(args, 2)))?;
    natutil::fset(ctx.machine(), this, "type", "I", Value::Int(natutil::int_arg(args, 3)))?;
    natutil::fset(ctx.machine(), this, "code", "I", Value::Int(natutil::int_arg(args, 4)))?;
    natutil::fset(
        ctx.machine(),
        this,
        "modifiers",
        "I",
        Value::Int(natutil::int_arg(args, 5)),
    )?;
    natutil::fset(
        ctx.machine(),
        this,
        "when",
        "J",
        Value::Long(natutil::long_arg(args, 6)),
    )?;
    Ok(None)
}

/// The constructor for typed characters: source, family, character, time.
fn user_event_init_typed(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "UserEvent.<init>(typed)")?;
    let source = natutil::ref_arg(args, 1);
    natutil::set_source(ctx.machine(), this, source)?;
    let family = natutil::int_arg(args, 2);
    let key_char = natutil::int_arg(args, 3);
    natutil::fset(ctx.machine(), this, "family", "I", Value::Int(family))?;
    natutil::fset(ctx.machine(), this, "type", "I", Value::Int(KEY_TYPED))?;
    natutil::fset(ctx.machine(), this, "code", "I", Value::Int(key_char))?;
    natutil::fset(ctx.machine(), this, "modifiers", "I", Value::Int(0))?;
    natutil::fset(
        ctx.machine(),
        this,
        "when",
        "J",
        Value::Long(natutil::long_arg(args, 4)),
    )?;
    Ok(None)
}

fn ue_getter(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
    field: &str,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, &format!("UserEvent.{field}"))?;
    let v = natutil::fget_i32(ctx.machine(), this, field)?;
    Ok(Some(Value::Int(v)))
}

fn ue_get_family(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    ue_getter(args, ctx, s, "family")
}
fn ue_get_type(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    ue_getter(args, ctx, s, "type")
}
fn ue_get_code(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    ue_getter(args, ctx, s, "code")
}
fn ue_get_modifiers(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    ue_getter(args, ctx, s, "modifiers")
}

/// The low 16 bits of the code.
fn ue_get_key_char(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "UserEvent.getKeyChar")?;
    let code = natutil::fget_i32(ctx.machine(), this, "code")?;
    Ok(Some(Value::Int(code as u16 as i32)))
}

fn ue_get_when(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "UserEvent.getWhen")?;
    let when = natutil::fget_i64(ctx.machine(), this, "when")?;
    Ok(Some(Value::Long(when)))
}

/// Tests AWT modifier masks: SHIFT is 1, CTRL 2, META 4 and ALT 8.
fn ue_modifier_flag(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
    mask: i32,
    what: &str,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, what)?;
    let mods = natutil::fget_i32(ctx.machine(), this, "modifiers")?;
    Ok(Some(Value::Int(mods & mask)))
}

fn ue_is_shift(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    ue_modifier_flag(args, ctx, s, 1, "UserEvent.isShiftDown")
}
fn ue_is_control(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    ue_modifier_flag(args, ctx, s, 2, "UserEvent.isControlDown")
}
fn ue_is_meta(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    ue_modifier_flag(args, ctx, s, 4, "UserEvent.isMetaDown")
}
fn ue_is_alt(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    ue_modifier_flag(args, ctx, s, 8, "UserEvent.isAltDown")
}

fn uo_masked_event_init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "UOMaskedEvent.<init>")?;
    let source = natutil::ref_arg(args, 1);
    natutil::set_source(ctx.machine(), this, source)?;
    natutil::fset(
        ctx.machine(),
        this,
        "position",
        "I",
        Value::Int(natutil::int_arg(args, 2)),
    )?;
    Ok(None)
}

fn uo_masked_get_position(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "UOMaskedEvent.getUOMaskPosition")?;
    let pos = natutil::fget_i32(ctx.machine(), this, "position")?;
    Ok(Some(Value::Int(pos)))
}


/// The application context of the calling thread, by its thread group; null outside an application.
fn current_context(ctx: &mut NativeCtx<'_>, s: &Session) -> JRef {
    match ctx.machine().thread_table().current() {
        Some(rec) => s.context_by_group(&rec.group()).unwrap_or(JRef::NULL),
        None => JRef::NULL,
    }
}

fn event_manager_instance(ctx: &mut NativeCtx<'_>, s: &Session) -> Result<JRef, JavaFault> {
    if let Some(em) = s.event_manager() {
        return Ok(em);
    }
    let em = natutil::alloc(ctx.machine(), EVENT_MANAGER)?;
    s.set_event_manager(ctx.machine(), em);
    Ok(em)
}

fn em_get_instance(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let em = event_manager_instance(ctx, s)?;
    Ok(Some(Value::Ref(em)))
}

fn em_shutdown(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    s.drop_ue_items(|_| true);
    for l in s.status_listeners(ctx.machine()) {
        s.remove_status_listener(l);
    }
    Ok(None)
}

fn send_ue_status_event(
    ctx: &mut NativeCtx<'_>,
    s: &Session,
    class: &str,
    repo: JRef,
) -> Result<(), JavaFault> {
    let event = natutil::alloc(ctx.machine(), class)?;
    natutil::set_source(ctx.machine(), event, repo)?;
    davic::resources::send_status_event(ctx, s, event);
    Ok(())
}

/// Whether the holder of an exclusive registration agrees to lose it.
fn gives_up(ctx: &mut NativeCtx<'_>, s: &Session, holder: &UeItem) -> bool {
    let answer = ctx.call_method(
        holder.client.unwrap_or(JRef::NULL),
        "requestRelease",
        "(Lorg/davic/resources/ResourceProxy;Ljava/lang/Object;)Z",
        &[Value::Ref(holder.repo), Value::Ref(JRef::NULL)],
    );
    if let Err(e) = &answer {
        s.log("error", EVENT_MANAGER, &format!("a resource client failed: {e}"));
    }
    answer == Ok(Value::Int(1))
}

/// Makes `keys` free for `app`: asks every other application that holds one of them. The first
/// refusal ends it, and what was given up before stays given up.
fn free_keys(ctx: &mut NativeCtx<'_>, s: &Session, app: JRef, keys: &[UeKey]) -> Result<bool, JavaFault> {
    let mut holders = s.ue_items(ctx.machine());
    holders.retain(|i| i.exclusive && i.context != app && i.events.iter().any(|k| keys.contains(k)));
    for holder in holders {
        if !gives_up(ctx, s, &holder) {
            return Ok(false);
        }
        s.drop_ue_items(|i| {
            i.exclusive && (i.context, i.repo, i.client, i.listener)
                == (holder.context, holder.repo, holder.client, holder.listener)
        });
        send_ue_status_event(ctx, s, USER_EVENT_AVAILABLE_EVENT, holder.repo)?;
    }
    Ok(true)
}

/// What the repository holds now; adding to it later changes no registration.
fn repo_keys_of(ctx: &mut NativeCtx<'_>, repo: JRef) -> Result<Vec<UeKey>, JavaFault> {
    let Value::Ref(triples) = ctx.call_method(repo, "triples", "()[I", &[])? else { return Ok(Vec::new()) };
    let machine = ctx.machine();
    let all = crate::awt::list::read_ints(machine, triples, 0, machine.arr_len_of(triples)? as i32)?;
    Ok(all.as_chunks::<3>().0.iter().map(|&[a, b, c]| (a, b, c)).collect())
}

fn em_add_exclusive(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let listener = natutil::ref_arg(args, 1);
    let client = natutil::ref_arg(args, 2);
    let repo = natutil::ref_arg(args, 3);
    if client.is_null() {
        return Err(JavaFault::IllegalArgumentException {
            what: "addUserEventListener: null client".to_string(),
        });
    }
    if listener.is_null() || repo.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let my_context = current_context(ctx, s);
    if my_context.is_null() {
        s.log(
            "error",
            EVENT_MANAGER,
            "addUserEventListener: no current context — rejected (recorded deviation)",
        );
        return Ok(Some(Value::Int(0)));
    }
    let keys = repo_keys_of(ctx, repo)?;
    if !free_keys(ctx, s, my_context, &keys)? {
        return Ok(Some(Value::Int(0)));
    }
    let mut items = s.ue_items(ctx.machine());
    items.push(UeItem {
        context: my_context,
        listener: Some(listener),
        client: Some(client),
        repo,
        exclusive: true,
        events: keys,
    });
    s.set_ue_items(ctx.machine(), items);
    send_ue_status_event(ctx, s, USER_EVENT_UNAVAILABLE_EVENT, repo)?;
    Ok(Some(Value::Int(1)))
}

fn em_add_shared(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let listener = natutil::ref_arg(args, 1);
    let repo = natutil::ref_arg(args, 2);
    if listener.is_null() || repo.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let my_context = current_context(ctx, s);
    if my_context.is_null() {
        s.log(
            "error",
            EVENT_MANAGER,
            "addUserEventListener(shared): no current context — rejected (recorded deviation)",
        );
        return Ok(None);
    }
    let mut items = s.ue_items(ctx.machine());
    items.push(UeItem {
        context: my_context,
        listener: Some(listener),
        client: None,
        repo,
        exclusive: false,
        events: repo_keys_of(ctx, repo)?,
    });
    s.set_ue_items(ctx.machine(), items);
    Ok(None)
}

fn em_remove(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let listener = natutil::ref_arg(args, 1);
    if listener.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let my_context = current_context(ctx, s);
    let items = s.ue_items(ctx.machine());
    let mut keep: Vec<UeItem> = Vec::with_capacity(items.len());
    for item in items {
        let matches = item.listener == Some(listener)
            && (my_context.is_null() || item.context == my_context);
        if matches {
            if item.exclusive {
                send_ue_status_event(ctx, s, USER_EVENT_AVAILABLE_EVENT, item.repo)?;
            }
        } else {
            keep.push(item);
        }
    }
    s.set_ue_items(ctx.machine(), keep);
    Ok(None)
}

fn em_add_awt_exclusive(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let client = natutil::ref_arg(args, 1);
    let repo = natutil::ref_arg(args, 2);
    if client.is_null() {
        return Err(JavaFault::IllegalArgumentException {
            what: "addExclusiveAccessToAWTEvent: null client".to_string(),
        });
    }
    if repo.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let my_context = current_context(ctx, s);
    if my_context.is_null() {
        s.log(
            "error",
            EVENT_MANAGER,
            "addExclusiveAccessToAWTEvent: no current context — rejected",
        );
        return Ok(Some(Value::Int(0)));
    }
    let keys = repo_keys_of(ctx, repo)?;
    if !free_keys(ctx, s, my_context, &keys)? {
        return Ok(Some(Value::Int(0)));
    }
    let mut items = s.ue_items(ctx.machine());
    items.push(UeItem {
        context: my_context,
        listener: None,
        client: Some(client),
        repo,
        exclusive: true,
        events: keys,
    });
    s.set_ue_items(ctx.machine(), items);
    send_ue_status_event(ctx, s, USER_EVENT_UNAVAILABLE_EVENT, repo)?;
    Ok(Some(Value::Int(1)))
}

fn em_remove_awt_exclusive(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let client = natutil::ref_arg(args, 1);
    if client.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let my_context = current_context(ctx, s);
    let items = s.ue_items(ctx.machine());
    let mut keep: Vec<UeItem> = Vec::with_capacity(items.len());
    for item in items {
        let matches = item.listener.is_none()
            && item.client == Some(client)
            && (my_context.is_null() || item.context == my_context);
        if matches {
            send_ue_status_event(ctx, s, USER_EVENT_AVAILABLE_EVENT, item.repo)?;
        } else {
            keep.push(item);
        }
    }
    s.set_ue_items(ctx.machine(), keep);
    Ok(None)
}

fn em_add_status_listener(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let listener = natutil::ref_arg(args, 1);
    if listener.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    s.add_status_listener(ctx.machine(), listener);
    Ok(None)
}

fn em_remove_status_listener(
    args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    s.remove_status_listener(natutil::ref_arg(args, 1));
    Ok(None)
}

/// Queues the event on the application that registered the item; false when it did not take it.
fn deliver_to_item(machine: &mut Machine, session: &Session, item: &UeItem, event: JRef) -> bool {
    let Some(listener) = item.listener else {
        return false;
    };
    let queued = natutil::alloc(machine, USER_EVENT_CALLBACK).and_then(|callback| {
        let fields = [
            ("listener", "Lorg/dvb/event/UserEventListener;", listener),
            ("event", "Lorg/dvb/event/UserEvent;", event),
        ];
        for (name, desc, value) in fields {
            natutil::fset(machine, callback, name, desc, Value::Ref(value))?;
        }
        enqueue(machine, session, item.context, Queue::UserEvents, callback).map_err(natutil::jf)
    });
    queued.unwrap_or_else(|e| {
        session.log("error", EVENT_MANAGER, &format!("a key was not queued: {e}"));
        false
    })
}

/// Hands a key to whoever wants it; false when nobody does. An exclusive registration keeps the key
/// from everyone else: one for AWT events while its application has the focus, or one of a listener.
fn route_key(machine: &mut Machine, session: &Session, event: JRef, key: UeKey, modifiers: i32) -> bool {
    let mut wanting = session.ue_items(machine);
    wanting.retain(|item| item.contains(key));
    let focused = crate::gui::focus::focus_context(machine, session);
    let to_components = |machine: &mut Machine| {
        let (_, stroke, code) = key;
        crate::gui::focus::post_key(machine, session, stroke, modifiers, code).unwrap_or_else(|e| {
            session.log("error", EVENT_MANAGER, &format!("a key did not reach the components: {e}"));
            false
        })
    };

    if wanting.iter().any(|item| item.awt_exclusive() && Some(item.context) == focused) {
        to_components(machine);
        // The registration uses the key up even if no component listens.
        return true;
    }
    if let Some(owner) = wanting.iter().find(|item| item.ue_exclusive()) {
        return deliver_to_item(machine, session, owner, event);
    }
    let mut wanted = to_components(machine);
    for item in wanting.iter().filter(|item| !item.exclusive) {
        wanted |= deliver_to_item(machine, session, item, event);
    }
    wanted
}

fn em_receive_key_n(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "EventManager.receiveKeyEventN")?;
    let type_ = natutil::int_arg(args, 1);
    let modifiers = natutil::int_arg(args, 2);
    let code = natutil::int_arg(args, 3);
    let when = ctx.machine().current_time_millis();
    let ue = mint_user_event(
        ctx.machine(),
        this,
        UEF_KEY_EVENT,
        type_,
        code,
        modifiers,
        when,
    )?;
    let key: UeKey = (UEF_KEY_EVENT, type_, code);
    let result = route_key(ctx.machine(), s, ue, key, modifiers);
    Ok(Some(Value::Int(result as i32)))
}

fn em_receive_key(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    em_receive_key_n(args, ctx, s)?;
    Ok(None)
}

/// A key from the host: the low 16 bits name it, bits 31, 30 and 29 ask for pressed, typed and
/// released. False when the key is unknown or nobody wants it.
pub fn receive_key(machine: &mut Machine, session: &Session, param: i32) -> bool {
    let raw = param & 0xffff;
    let flagged = |bit: i32| param & (1 << bit) != 0;
    if raw == VK_MOUSE_ACTIVATE {
        return mouse::activate(machine, session, [flagged(31), flagged(30), flagged(29)]);
    }
    let Some(code) = vk_from_param(raw) else {
        session.log(
            "error",
            EVENT_MANAGER,
            &format!(
                "receive_key: unknown key param {param:#x}"
            ),
        );
        return false;
    };
    let strokes = [(1 << 31, KEY_PRESSED), (1 << 30, KEY_TYPED), (1 << 29, KEY_RELEASED)];
    let wanted = strokes.into_iter().filter(|(flag, _)| param & flag != 0).map(|(_, type_)| type_);
    machine.local_frame(|machine| deliver_keys(machine, session, wanted, code))
}

/// Presses, types and releases a key given as its AWT code.
pub fn inject_key(machine: &mut Machine, session: &Session, code: i32) -> bool {
    machine.local_frame(|machine| deliver_keys(machine, session, [KEY_PRESSED, KEY_TYPED, KEY_RELEASED], code))
}

fn deliver_keys(
    machine: &mut Machine,
    session: &Session,
    types: impl IntoIterator<Item = i32>,
    code: i32,
) -> bool {
    let plane = GuiState::lock(session).plane();
    plane.watch().key();
    let em = match event_manager_object(machine, session) {
        Ok(em) => em,
        Err(e) => {
            session.log("error", EVENT_MANAGER, &format!("receive_key: {e}"));
            return false;
        }
    };
    let mut result = false;
    for type_ in types {
        result |= deliver_key(machine, session, em, type_, code);
    }
    result
}

fn event_manager_object(machine: &mut Machine, session: &Session) -> Result<JRef, JavaFault> {
    if let Some(em) = session.event_manager() {
        return Ok(em);
    }
    let em = natutil::alloc(machine, EVENT_MANAGER)?;
    session.set_event_manager(machine, em);
    Ok(em)
}

fn deliver_key(machine: &mut Machine, session: &Session, em: JRef, type_: i32, code: i32) -> bool {
    let ue = match mint_user_event(
        machine,
        em,
        UEF_KEY_EVENT,
        type_,
        code,
        0,
        machine.current_time_millis(),
    ) {
        Ok(ue) => ue,
        Err(e) => {
            session.log("error", EVENT_MANAGER, &format!("deliver_key: {e}"));
            return false;
        }
    };
    let key: UeKey = (UEF_KEY_EVENT, type_, code);
    route_key(machine, session, ue, key, 0)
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
        reg!(USER_EVENT, "<init>", "(Ljava/lang/Object;IIIIJ)V", user_event_init);
        reg!(USER_EVENT, "<init>", "(Ljava/lang/Object;ICJ)V", user_event_init_typed);
        reg!(USER_EVENT, "getFamily", "()I", ue_get_family);
        reg!(USER_EVENT, "getType", "()I", ue_get_type);
        reg!(USER_EVENT, "getCode", "()I", ue_get_code);
        reg!(USER_EVENT, "getKeyChar", "()C", ue_get_key_char);
        reg!(USER_EVENT, "getModifiers", "()I", ue_get_modifiers);
        reg!(USER_EVENT, "isShiftDown", "()Z", ue_is_shift);
        reg!(USER_EVENT, "isControlDown", "()Z", ue_is_control);
        reg!(USER_EVENT, "isMetaDown", "()Z", ue_is_meta);
        reg!(USER_EVENT, "isAltDown", "()Z", ue_is_alt);
        reg!(USER_EVENT, "getWhen", "()J", ue_get_when);
        reg!(UO_MASKED_EVENT, "<init>", "(Ljava/lang/Object;I)V", uo_masked_event_init);
        reg!(
            UO_MASKED_EVENT,
            "getUOMaskPosition",
            "()I",
            uo_masked_get_position
        );
        reg!(EVENT_MANAGER, "<init>", "()V", em_init);
        reg!(EVENT_MANAGER, "getInstance", "()Lorg/dvb/event/EventManager;", em_get_instance);
        reg!(EVENT_MANAGER, "shutdown", "()V", em_shutdown);
        reg!(
            EVENT_MANAGER,
            "addUserEventListener",
            "(Lorg/dvb/event/UserEventListener;Lorg/davic/resources/ResourceClient;Lorg/dvb/event/UserEventRepository;)Z",
            em_add_exclusive
        );
        reg!(
            EVENT_MANAGER,
            "addUserEventListener",
            "(Lorg/dvb/event/UserEventListener;Lorg/dvb/event/UserEventRepository;)V",
            em_add_shared
        );
        reg!(
            EVENT_MANAGER,
            "removeUserEventListener",
            "(Lorg/dvb/event/UserEventListener;)V",
            em_remove
        );
        reg!(
            EVENT_MANAGER,
            "addExclusiveAccessToAWTEvent",
            "(Lorg/davic/resources/ResourceClient;Lorg/dvb/event/UserEventRepository;)Z",
            em_add_awt_exclusive
        );
        reg!(
            EVENT_MANAGER,
            "removeExclusiveAccessToAWTEvent",
            "(Lorg/davic/resources/ResourceClient;)V",
            em_remove_awt_exclusive
        );
        reg!(
            EVENT_MANAGER,
            "addResourceStatusEventListener",
            "(Lorg/davic/resources/ResourceStatusListener;)V",
            em_add_status_listener
        );
        reg!(
            EVENT_MANAGER,
            "removeResourceStatusEventListener",
            "(Lorg/davic/resources/ResourceStatusListener;)V",
            em_remove_status_listener
        );
        reg!(EVENT_MANAGER, "receiveKeyEvent", "(III)V", em_receive_key);
        reg!(EVENT_MANAGER, "receiveKeyEventN", "(III)Z", em_receive_key_n);
    });
}

fn em_init(
    _args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    Ok(None)
}