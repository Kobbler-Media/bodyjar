//! `javax.tv.util` timers, built on `java.util.Timer`, and the `javax.tv.media` types.
//!
//! Timer and spec state lives in the `Session`; the Java objects have no fields of their own.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ACCESS_ABSTRACT, ACCESS_INTERFACE, ACCESS_NATIVE, ACCESS_PRIVATE, ACCESS_PUBLIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::mem::JRef;
use bdj_vm::{Machine, Value, JavaFault};

use crate::natutil;
use crate::session::Session;
use crate::app::context;

pub const TV_TIMER: &str = "javax/tv/util/TVTimer";
/// `javax/tv/util/ApplicationTimer`.
pub const APPLICATION_TIMER: &str = "javax/tv/util/ApplicationTimer";

// Xlets test a player's controls against these types, which throws when they are missing.
pub const AWT_VIDEO_SIZE_CONTROL: &str = "javax/tv/media/AWTVideoSizeControl";
pub const AWT_VIDEO_SIZE: &str = "javax/tv/media/AWTVideoSize";
pub const MEDIA_SELECT_CONTROL: &str = "javax/tv/media/MediaSelectControl";
pub const MEDIA_SELECT_LISTENER: &str = "javax/tv/media/MediaSelectListener";
pub const MEDIA_SELECT_EVENT: &str = "javax/tv/media/MediaSelectEvent";

const OBJECT: &str = "java/lang/Object";
const EVENT_OBJECT: &str = "java/util/EventObject";
const EVENT_OBJECT_LISTENER: &str = "java/util/EventListener";


pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (AWT_VIDEO_SIZE_CONTROL, awt_video_size_control_bytes()),
        (AWT_VIDEO_SIZE, awt_video_size_bytes()),
        (MEDIA_SELECT_CONTROL, media_select_control_bytes()),
        (MEDIA_SELECT_LISTENER, media_select_listener_bytes()),
        (MEDIA_SELECT_EVENT, media_select_event_bytes()),
    ]
}


pub fn awt_video_size_control_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, desc) in [
        ("getSize", "()Ljavax/tv/media/AWTVideoSize;"),
        ("getDefaultSize", "()Ljavax/tv/media/AWTVideoSize;"),
        ("getSourceVideoSize", "()Ljava/awt/Dimension;"),
        ("setSize", "(Ljavax/tv/media/AWTVideoSize;)Z"),
        ("checkSize", "(Ljavax/tv/media/AWTVideoSize;)Ljavax/tv/media/AWTVideoSize;"),
    ] {
        b.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, name, desc);
    }
    b.build_with_interfaces(
        AWT_VIDEO_SIZE_CONTROL,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[crate::jmf::CONTROL],
    )
}

pub fn awt_video_size_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE, "source", "Ljava/awt/Rectangle;");
    b.field(ACCESS_PRIVATE, "dest", "Ljava/awt/Rectangle;");
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Ljava/awt/Rectangle;Ljava/awt/Rectangle;)V");
    for (name, desc) in [
        ("getSource", "()Ljava/awt/Rectangle;"),
        ("getDestination", "()Ljava/awt/Rectangle;"),
        ("getXScale", "()F"),
        ("getYScale", "()F"),
    ] {
        b.method(nat, name, desc);
    }
    b.build(AWT_VIDEO_SIZE, Some(OBJECT), ACCESS_PUBLIC)
}

pub fn media_select_control_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, desc) in [
        ("select", "(Ljavax/tv/locator/Locator;)V"),
        ("select", "([Ljavax/tv/locator/Locator;)V"),
        ("add", "(Ljavax/tv/locator/Locator;)V"),
        ("remove", "(Ljavax/tv/locator/Locator;)V"),
        ("replace", "(Ljavax/tv/locator/Locator;Ljavax/tv/locator/Locator;)V"),
        (
            "addMediaSelectListener",
            "(Ljavax/tv/media/MediaSelectListener;)V",
        ),
        (
            "removeMediaSelectListener",
            "(Ljavax/tv/media/MediaSelectListener;)V",
        ),
        ("getCurrentSelection", "()[Ljavax/tv/locator/Locator;"),
    ] {
        b.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, name, desc);
    }
    b.build_with_interfaces(
        MEDIA_SELECT_CONTROL,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[crate::jmf::CONTROL],
    )
}

pub fn media_select_listener_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(
        ACCESS_PUBLIC | ACCESS_ABSTRACT,
        "selectionComplete",
        "(Ljavax/tv/media/MediaSelectEvent;)V",
    );
    b.build_with_interfaces(
        MEDIA_SELECT_LISTENER,
        Some(OBJECT),
        ACCESS_PUBLIC | ACCESS_INTERFACE,
        &[EVENT_OBJECT_LISTENER],
    )
}

pub fn media_select_event_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE, "controller", "Ljavax/media/Controller;");
    b.field(
        ACCESS_PRIVATE,
        "selection",
        "[Ljavax/tv/locator/Locator;",
    );
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat, "<init>", "(Ljavax/media/Controller;[Ljavax/tv/locator/Locator;)V");
    b.method(nat, "getController", "()Ljavax/media/Controller;");
    b.method(nat, "getSelection", "()[Ljavax/tv/locator/Locator;");
    b.build(MEDIA_SELECT_EVENT, Some(EVENT_OBJECT), ACCESS_PUBLIC)
}

/// A timer for one application; its context keeps it.
pub fn create_timer(ctx: &mut NativeCtx<'_>) -> Result<JRef, JavaFault> {
    let timer = natutil::alloc(ctx.machine(), APPLICATION_TIMER)?;
    natutil::call_void(ctx, timer, "<init>", "()V", &[])?;
    Ok(timer)
}

/// The calling app's timer, made on first use; null outside an app.
fn get_timer(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let app = context::current(ctx.machine(), s).and_then(|app| Some((app, s.context(app)?)));
    let Some((app, record)) = app else {
        s.log("error", TV_TIMER, "no timer for a thread outside every application");
        return Ok(Some(Value::Ref(JRef::NULL)));
    };
    match record.tv_timer {
        Some(t) => Ok(Some(Value::Ref(t))),
        None => {
            let t = create_timer(ctx)?;
            s.set_tv_timer(ctx.machine(), app, Some(t));
            Ok(Some(Value::Ref(t)))
        }
    }
}


/// Keeps the caller's rectangles; libbluray clones them.
fn avsize_init(args: &[Value], ctx: &mut NativeCtx<'_>, _s: &Session) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AWTVideoSize.<init>")?;
    for (field, i) in [("source", 1usize), ("dest", 2)] {
        natutil::fset(
            ctx.machine(),
            this,
            field,
            "Ljava/awt/Rectangle;",
            Value::Ref(natutil::ref_arg(args, i)),
        )?;
    }
    Ok(None)
}

fn avsize_get_source(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AWTVideoSize.getSource")?;
    let r = natutil::fget_ref(ctx.machine(), this, "source")?;
    Ok(Some(Value::Ref(r)))
}

fn avsize_get_dest(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AWTVideoSize.getDestination")?;
    let r = natutil::fget_ref(ctx.machine(), this, "dest")?;
    Ok(Some(Value::Ref(r)))
}

fn avsize_get_xscale(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AWTVideoSize.getXScale")?;
    let src = natutil::fget_ref(ctx.machine(), this, "source")?;
    let dst = natutil::fget_ref(ctx.machine(), this, "dest")?;
    let sw = natutil::fget_i32(ctx.machine(), src, "width")? as f32;
    let dw = natutil::fget_i32(ctx.machine(), dst, "width")? as f32;
    Ok(Some(Value::Float(dw / sw)))
}

fn avsize_get_yscale(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "AWTVideoSize.getYScale")?;
    let src = natutil::fget_ref(ctx.machine(), this, "source")?;
    let dst = natutil::fget_ref(ctx.machine(), this, "dest")?;
    let sh = natutil::fget_i32(ctx.machine(), src, "height")? as f32;
    let dh = natutil::fget_i32(ctx.machine(), dst, "height")? as f32;
    Ok(Some(Value::Float(dh / sh)))
}

fn ms_event_init(args: &[Value], ctx: &mut NativeCtx<'_>, _s: &Session) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "MediaSelectEvent.<init>")?;
    let controller = natutil::ref_arg(args, 1);
    natutil::set_source(ctx.machine(), this, controller)?;
    natutil::fset(
        ctx.machine(),
        this,
        "controller",
        "Ljavax/media/Controller;",
        Value::Ref(controller),
    )?;
    natutil::fset(
        ctx.machine(),
        this,
        "selection",
        "[Ljavax/tv/locator/Locator;",
        Value::Ref(natutil::ref_arg(args, 2)),
    )?;
    Ok(None)
}

fn ms_event_get_controller(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "MediaSelectEvent.getController")?;
    Ok(Some(Value::Ref(natutil::fget_ref(
        ctx.machine(),
        this,
        "controller",
    )?)))
}

fn ms_event_get_selection(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "MediaSelectEvent.getSelection")?;
    Ok(Some(Value::Ref(natutil::fget_ref(
        ctx.machine(),
        this,
        "selection",
    )?)))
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
        reg!(
            TV_TIMER,
            "getTimer",
            "()Ljavax/tv/util/TVTimer;",
            get_timer
        );
        reg!(AWT_VIDEO_SIZE, "<init>", "(Ljava/awt/Rectangle;Ljava/awt/Rectangle;)V", avsize_init);
        reg!(AWT_VIDEO_SIZE, "getSource", "()Ljava/awt/Rectangle;", avsize_get_source);
        reg!(AWT_VIDEO_SIZE, "getDestination", "()Ljava/awt/Rectangle;", avsize_get_dest);
        reg!(AWT_VIDEO_SIZE, "getXScale", "()F", avsize_get_xscale);
        reg!(AWT_VIDEO_SIZE, "getYScale", "()F", avsize_get_yscale);
        reg!(MEDIA_SELECT_EVENT, "<init>", "(Ljavax/media/Controller;[Ljavax/tv/locator/Locator;)V", ms_event_init);
        reg!(MEDIA_SELECT_EVENT, "getController", "()Ljavax/media/Controller;", ms_event_get_controller);
        reg!(MEDIA_SELECT_EVENT, "getSelection", "()[Ljavax/tv/locator/Locator;", ms_event_get_selection);
    });
}