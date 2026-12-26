//! `FrameAccurateAnimation`: the lifecycle shared by every frame-accurate animation.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component;
use crate::awt::list;
use crate::bean::{self, string, TO_STRING};
use crate::gui::queue;
use crate::natutil::{fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, float, m, nop, prot, prot_field, stat, ClassDef, Ret};
use crate::app::context;

use super::player::{Player, Show};
use super::{params, runner};

pub const ANIMATION: &str = "org/bluray/ui/FrameAccurateAnimation";
const PARAMS_DESC: &str = "Lorg/bluray/ui/AnimationParameters;";

const RATES: [f32; 6] = [23.976, 24.0, 25.0, 29.97, 50.0, 59.94];

pub static CLASSES: [ClassDef; 1] = [ClassDef::abstract_class(ANIMATION, component::COMPONENT)
    .fields(&[
        float("FRAME_RATE_23_976", RATES[0]),
        float("FRAME_RATE_24", RATES[1]),
        float("FRAME_RATE_25", RATES[2]),
        float("FRAME_RATE_29_97", RATES[3]),
        float("FRAME_RATE_50", RATES[4]),
        float("FRAME_RATE_59_94", RATES[5]),
        prot_field("running", "Z"),
        prot_field("params", PARAMS_DESC),
        field("player", "I"),
        field("thread", "Ljava/lang/Thread;"),
    ])
    .methods(&[
        stat("getDefaultFrameRate", "()F", |_, _, s| Ok(Some(Value::Float(s.animations().rate())))),
        stat("setDefaultFrameRate", "(F)Z", |a, _, s| {
            let Some(Value::Float(rate)) = a.first() else { return Ok(Some(Value::Int(0))) };
            Ok(Some(Value::Int(s.animations().set_rate(*rate) as i32)))
        }),
        m("<init>", "()V", |a, c, s| {
            init(c, s, recv(a, "FrameAccurateAnimation.<init>")?, JRef::NULL, Show::Paint)?;
            Ok(None)
        }),
        m("<init>", "(Lorg/bluray/ui/AnimationParameters;)V", |a, c, s| {
            let params = bean::non_null(a, 1)?;
            init(c, s, recv(a, "FrameAccurateAnimation.<init>")?, params, Show::Paint)?;
            Ok(None)
        }),
        m("start", "()V", start),
        m("stop", "()V", |a, c, s| {
            stop(c, s, recv(a, "FrameAccurateAnimation.stop")?)?;
            Ok(None)
        }),
        m("destroy", "()V", |a, c, s| {
            let this = recv(a, "FrameAccurateAnimation.destroy")?;
            stop(c, s, this)?;
            queue::call_void(c.machine(), this, "destroyImpl", "()V", &[])?;
            forget(c, s, this)?;
            Ok(None)
        }),
        m("finalize", "()V", |a, c, s| {
            forget(c, s, recv(a, "FrameAccurateAnimation.finalize")?)?;
            Ok(None)
        }),
        prot("startImpl", "()V", |a, c, s| {
            runner::launch(c, s, recv(a, "FrameAccurateAnimation.startImpl")?)?;
            Ok(None)
        }),
        prot("stopImpl", "()V", |a, c, s| {
            halt(c, s, recv(a, "FrameAccurateAnimation.stopImpl")?)?;
            Ok(None)
        }),
        prot("destroyImpl", "()V", |a, c, s| {
            halt(c, s, recv(a, "FrameAccurateAnimation.destroyImpl")?)?;
            Ok(None)
        }),
        m("isAnimated", "()Z", |a, c, s| {
            let p = player_of(c.machine(), s, recv(a, "FrameAccurateAnimation.isAnimated")?)?;
            Ok(Some(Value::Int(p.is_some_and(|p| p.playing()) as i32)))
        }),
        m("getCompletedFrameCount", "()J", |a, c, s| {
            let p = player_of(c.machine(), s, recv(a, "getCompletedFrameCount")?)?;
            Ok(Some(Value::Long(p.map_or(0, |p| p.completed()) as i64)))
        }),
        m("getFrameRate", "()F", |a, c, s| {
            let p = player_of(c.machine(), s, recv(a, "getFrameRate")?)?;
            Ok(Some(Value::Float(p.map_or_else(|| s.animations().rate(), |p| p.rate))))
        }),
        m("getRepeatCounts", "()[I", |a, c, _| {
            let params = fget_ref(c.machine(), recv(a, "getRepeatCounts")?, "params")?;
            if fget_ref(c.machine(), params, "repeatCount")?.is_null() {
                return Ok(Some(Value::Ref(JRef::NULL)));
            }
            let counts = params::repeats(c, params)?;
            Ok(Some(Value::Ref(list::new_int_array(c.machine(), &counts)?)))
        }),
        m("getThreadPriority", "()I", |a, c, _| {
            let params = fget_ref(c.machine(), recv(a, "getThreadPriority")?, "params")?;
            Ok(Some(Value::Int(fget_i32(c.machine(), params, "threadPriority")?)))
        }),
        m("setThreadPriority", "(I)V", set_priority),
        m("resetStartStopTime", "(Lorg/bluray/ui/FrameAccurateAnimationTimer;)V", |a, c, s| {
            let this = recv(a, "resetStartStopTime")?;
            let params = fget_ref(c.machine(), this, "params")?;
            params::set_timer(a, c, params)?;
            let window = params::window_ms(c, params)?;
            if let Some(p) = player_of(c.machine(), s, this)? {
                p.lock().window = window;
                p.wake();
            }
            Ok(None)
        }),
        m("paint", "(Ljava/awt/Graphics;)V", nop),
        m("toString", TO_STRING, |_, c, _| string(c, "FrameAccurateAnimation")),
    ])];

pub struct Animations {
    inner: Mutex<Inner>,
}

struct Inner {
    rate: f32,
    next_id: i32,
    players: HashMap<i32, Arc<Player>>,
}

impl Default for Animations {
    fn default() -> Animations {
        Animations { inner: Mutex::new(Inner { rate: 25.0, next_id: 1, players: HashMap::new() }) }
    }
}

impl Animations {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn rate(&self) -> f32 {
        self.lock().rate
    }

    fn set_rate(&self, rate: f32) -> bool {
        let known = RATES.contains(&rate);
        if known {
            self.lock().rate = rate;
        }
        known
    }

    fn add(&self, p: Arc<Player>) -> i32 {
        let mut i = self.lock();
        let id = i.next_id;
        i.next_id = id.checked_add(1).unwrap_or(1);
        i.players.insert(id, p);
        id
    }

    fn get(&self, id: i32) -> Option<Arc<Player>> {
        self.lock().players.get(&id).cloned()
    }

    fn remove(&self, id: i32) -> Option<Arc<Player>> {
        self.lock().players.remove(&id)
    }

    fn of_context(&self, context: JRef) -> Vec<Arc<Player>> {
        self.lock().players.values().filter(|p| p.context == Some(context)).cloned().collect()
    }
}

/// Stop the animations of an application that ends.
pub fn forget_context(s: &Session, context: JRef) {
    for p in s.animations().of_context(context) {
        p.halt();
    }
}

pub fn init(
    c: &mut NativeCtx<'_>,
    s: &Session,
    this: JRef,
    from: JRef,
    show: Show,
) -> Result<(), JavaFault> {
    component::init(c.machine(), this)?;
    let own = params::copy(c, from)?;
    fset(c.machine(), this, "params", PARAMS_DESC, Value::Ref(own))?;
    let window = params::window_ms(c, own)?;
    let context = context::current(c.machine(), s);
    let id = s.animations().add(Player::new(s.animations().rate(), context, show, window));
    fset(c.machine(), this, "player", "I", Value::Int(id))
}

/// The clock and state of an animation; `None` once destroyed.
pub fn player_of(machine: &mut Machine, s: &Session, this: JRef) -> Result<Option<Arc<Player>>, JavaFault> {
    let id = fget_i32(machine, this, "player")?;
    Ok(s.animations().get(id))
}

fn start(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "FrameAccurateAnimation.start")?;
    let Some(p) = player_of(c.machine(), s, this)? else {
        return Err(JavaFault::IllegalStateException { what: "the animation was destroyed".into() });
    };
    if p.begin().is_none() {
        return Ok(None);
    }
    fset(c.machine(), this, "running", "Z", Value::Int(1))?;
    let started = queue::call_void(c.machine(), this, "startImpl", "()V", &[]);
    if started.is_err() {
        halt(c, s, this)?;
    }
    started.map(|()| None)
}

fn stop(c: &mut NativeCtx<'_>, s: &Session, this: JRef) -> Result<(), JavaFault> {
    if player_of(c.machine(), s, this)?.is_some_and(|p| p.playing()) {
        queue::call_void(c.machine(), this, "stopImpl", "()V", &[])?;
        halt(c, s, this)?;
    }
    Ok(())
}

fn halt(c: &mut NativeCtx<'_>, s: &Session, this: JRef) -> Result<(), JavaFault> {
    if let Some(p) = player_of(c.machine(), s, this)? {
        p.halt();
    }
    fset(c.machine(), this, "running", "Z", Value::Int(0))
}

fn forget(c: &mut NativeCtx<'_>, s: &Session, this: JRef) -> Result<(), JavaFault> {
    let id = fget_i32(c.machine(), this, "player")?;
    if let Some(p) = s.animations().remove(id) {
        p.halt();
    }
    fset(c.machine(), this, "player", "I", Value::Int(0))
}

fn set_priority(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "setThreadPriority")?;
    let params = fget_ref(c.machine(), this, "params")?;
    fset(c.machine(), params, "threadPriority", "I", Value::Int(int_arg(a, 1)))?;
    let thread = fget_ref(c.machine(), this, "thread")?;
    if !thread.is_null() {
        queue::call_void(c.machine(), thread, "setPriority", "(I)V", &a[1..2])?;
    }
    Ok(None)
}

/// The size argument of a factory times the scale factor, as the new object's bounds.
pub fn set_size(c: &mut NativeCtx<'_>, this: JRef, size: JRef, params: JRef) -> Result<(), JavaFault> {
    let scale = fget_i32(c.machine(), params, "scaleFactor")?;
    for f in ["width", "height"] {
        let v = fget_i32(c.machine(), size, f)?.saturating_mul(scale);
        fset(c.machine(), this, f, "I", Value::Int(v))?;
    }
    Ok(())
}

/// The images argument of a factory, all present.
pub fn image_items(c: &mut NativeCtx<'_>, a: &[Value], i: usize) -> Result<Vec<JRef>, JavaFault> {
    let items = list::array_items(c.machine(), ref_arg(a, i));
    if items.iter().any(|r| r.is_null()) {
        return Err(JavaFault::NullPointerException);
    }
    Ok(items)
}
