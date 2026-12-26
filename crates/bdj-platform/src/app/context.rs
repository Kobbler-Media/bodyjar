//! The natives of `org.bodyjar.AppContext`. The state is the `CtxRecord` in the `Session`.

use std::sync::Arc;

use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::native::NativeCtx;
use bdj_vm::objects::{heap_fault, str_from_utf16};
use bdj_vm::{JavaFault, Machine, Value, VmError};

use super::{CONTEXT, LOG};
use crate::dvb::application::{mint_app_id, DESTROYED, NOT_LOADED};
use crate::lifecycle::call_void;
use crate::natutil::{fget_i32, jf, recv, ref_arg};
use crate::session::{CtxRecord, Session};
use crate::table::Ret;

/// The queues an application is called on, apart from the AWT one.
#[derive(Clone, Copy, Debug)]
pub enum Queue {
    /// Title and application events.
    General,
    /// Player events.
    Media,
    /// Keys.
    UserEvents,
}

impl Queue {
    fn of(self, app: &CtxRecord) -> JRef {
        match self {
            Queue::General => app.callback_q,
            Queue::Media => app.media_q,
            Queue::UserEvents => app.user_q,
        }
    }
}

/// The application of the calling thread.
pub fn current(machine: &mut Machine, session: &Session) -> Option<JRef> {
    let group = machine.thread_table().current()?.group();
    session.context_by_group(&group)
}

/// Whether an application is gone or has been destroyed, and must not be called any more.
pub fn has_ended(machine: &mut Machine, session: &Session, app: JRef) -> bool {
    let Some(record) = session.context(app) else { return true };
    let state = record.proxy.and_then(|runner| fget_i32(machine, runner, "state").ok());
    // The runner soon goes from destroyed to not loaded.
    record.released || matches!(state, Some(DESTROYED | NOT_LOADED))
}

/// Queues a callback; false when the application has ended.
pub fn enqueue(
    machine: &mut Machine,
    session: &Session,
    app: JRef,
    queue: Queue,
    callback: JRef,
) -> Result<bool, VmError> {
    let open = session.context(app).filter(|r| !r.released).map(|r| queue.of(&r));
    let Some(target) = open.filter(|q| !q.is_null()) else {
        session.log("info", LOG, "callback dropped: the application has ended");
        return Ok(false);
    };
    call_void(machine, target, "put", "(Lorg/bodyjar/Callback;)V", &[Value::Ref(callback)])?;
    Ok(true)
}

/// Lets the queues finish, stops the timer, then forgets the application.
pub fn release(machine: &mut Machine, session: &Session, app: JRef) -> Result<(), VmError> {
    let Some(record) = session.context(app) else {
        return Ok(());
    };
    crate::bluray::ui::forget_context(session, app);
    crate::dvb::ixc::forget_context(session, app);
    for queue in [record.callback_q, record.awt_q, record.user_q, record.media_q] {
        if !queue.is_null() {
            call_void(machine, queue, "shutdown", "()V", &[])?;
        }
    }
    // Its thread would keep the timer, and everything the timer holds, alive.
    if let Some(timer) = record.tv_timer {
        if let Err(e) = call_void(machine, timer, "shutdown", "()V", &[]) {
            session.log("error", LOG, &format!("the timer did not stop: {e}"));
        }
        session.set_tv_timer(machine, app, None);
    }
    session.set_released(app);
    crate::gui::forget_context(session, app);
    crate::havi::reserve::forget_context(machine, session, app)?;
    // The calls above still use these objects.
    if let Some(record) = session.remove_context(app) {
        let mut handles = machine.memory().handles();
        for global in &record.globals {
            let _ = handles.demote_global(*global);
        }
    }
    Ok(())
}

fn receiver(args: &[Value], session: &Session) -> Result<(JRef, CtxRecord), JavaFault> {
    let this = recv(args, CONTEXT)?;
    let record = session.context(this).ok_or_else(|| JavaFault::IllegalStateException {
        what: format!("no live context for {this}"),
    })?;
    Ok((this, record))
}

fn text(ctx: &mut NativeCtx<'_>, string: JRef) -> Result<String, JavaFault> {
    if string.is_null() {
        return Ok(String::new());
    }
    Ok(str_from_utf16(&ctx.machine().str_units_of(string)?))
}

fn string_array(ctx: &mut NativeCtx<'_>, items: &[String]) -> Result<JRef, JavaFault> {
    let machine = ctx.machine();
    let class = machine.class_id("[Ljava/lang/String;");
    let element = machine.class_id("java/lang/String");
    let array = objmodel::alloc_ref_array(machine.memory_mut(), class, element, items.len() as i32)
        .map_err(heap_fault)?;
    for (i, item) in items.iter().enumerate() {
        let item = ctx.intern_string(item)?;
        ctx.machine().set_ref_slot(array, i as u32, item)?;
    }
    Ok(array)
}

fn property(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (_, app) = receiver(args, s)?;
    let key = text(ctx, ref_arg(args, 1))?;
    let value = match key.as_str() {
        "javax.tv.xlet.args" => string_array(ctx, &app.args)?,
        "dvb.org.id" => ctx.intern_string(&format!("{:x}", app.oid))?,
        "dvb.app.id" => ctx.intern_string(&format!("{:x}", app.aid))?,
        "org.dvb.application.appid" => mint_app_id(ctx.machine(), app.oid, app.aid)?,
        _ => {
            s.log("info", LOG, &format!("no xlet property {key}"));
            JRef::NULL
        }
    };
    Ok(Some(Value::Ref(value)))
}

fn set_arguments(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, _) = receiver(args, s)?;
    let array = ref_arg(args, 1);
    let len = if array.is_null() { 0 } else { ctx.machine().arr_len_of(array)? };
    let mut arguments = Vec::new();
    for i in 0..len {
        let item = ctx.machine().ref_slot(array, i)?;
        arguments.push(text(ctx, item)?);
    }
    s.set_args(this, arguments);
    Ok(None)
}

/// Resolved in the application's own classloader scope.
fn new_xlet(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (_, app) = receiver(args, s)?;
    let machine = ctx.machine();
    let class = machine.load_class_in(app.scope, &app.xlet_class).map_err(jf)?;
    let layout = machine.instance_layout(&class).map_err(jf)?;
    let xlet = machine.alloc_instance_obj(&class, &layout)?;
    call_void(machine, xlet, "<init>", "()V", &[]).map_err(jf)?;
    Ok(Some(Value::Ref(xlet)))
}

fn post_media(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(args, CONTEXT)?;
    let queued = enqueue(ctx.machine(), s, this, Queue::Media, ref_arg(args, 1)).map_err(jf)?;
    Ok(Some(Value::Int(queued.into())))
}

fn check_permission(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (_, app) = receiver(args, s)?;
    let permission = ref_arg(args, 1);
    if permission.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let class = ctx.machine().runtime_type_name(permission)?.replace('.', "/");
    crate::permissions::check_permission(s, &app, &class)?;
    Ok(None)
}

/// The classloader scope of the calling application, for `java.lang.ClassLoader`.
fn application_scope(_: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let app = current(ctx.machine(), s).and_then(|app| s.context(app));
    Ok(Some(Value::Int(app.map_or(0, |app| app.scope.0 as i32))))
}

type Native = fn(&[Value], &mut NativeCtx<'_>, &Session) -> Ret;

pub(super) fn register(machine: &mut Machine, session: &Arc<Session>) {
    /// Passes a request of the xlet on to its runner.
    fn ask_runner(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session, request: &str) -> Ret {
        if let Some(runner) = receiver(args, s)?.1.proxy {
            call_void(ctx.machine(), runner, request, "()V", &[]).map_err(jf)?;
        }
        Ok(None)
    }
    let natives: [(&str, &str, &str, Native); 10] = [
        (CONTEXT, "current", "()Lorg/bodyjar/AppContext;", |_, ctx, s| {
            Ok(Some(Value::Ref(current(ctx.machine(), s).unwrap_or(JRef::NULL))))
        }),
        (CONTEXT, "getXletProperty", "(Ljava/lang/String;)Ljava/lang/Object;", property),
        (CONTEXT, "notifyDestroyed", "()V", |a, ctx, s| ask_runner(a, ctx, s, "notifyDestroyed")),
        (CONTEXT, "notifyPaused", "()V", |a, ctx, s| ask_runner(a, ctx, s, "notifyPaused")),
        (CONTEXT, "resumeRequest", "()V", |a, ctx, s| ask_runner(a, ctx, s, "resume")),
        (CONTEXT, "checkPermission", "(Ljava/security/Permission;)V", check_permission),
        (CONTEXT, "postMedia", "(Lorg/bodyjar/Callback;)Z", post_media),
        (CONTEXT, "newXlet", "()Ljavax/tv/xlet/Xlet;", new_xlet),
        (CONTEXT, "setArguments", "([Ljava/lang/String;)V", set_arguments),
        ("java/lang/ClassLoader", "applicationScope", "()I", application_scope),
    ];
    machine.with_natives(|reg| {
        for (class, name, desc, native) in natives {
            let session = Arc::clone(session);
            reg.register(class, name, desc, move |args, ctx| native(args, ctx, &session));
        }
    });
}
