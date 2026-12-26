//! `HAnimateEffect`, shared by the animated widgets and mattes and stepped by a session timer.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::{bool_field, int_field};
use crate::gui;
use crate::natutil::{alloc, fget_i32, fget_ref, fset, int_arg, recv};
use crate::session::Session;
use crate::table::{field, m, ClassDef, Mixin, Ret};
use crate::app::context;

use super::fields::{bad_argument, is_a};
use super::navigate::is_on;
use super::visible::{self, hint, VISIBLE};
use super::{animation, matte};

const STEPPER: &str = "org/bodyjar/gui/AnimationStepper";
const STEPPER_DESC: &str = "Lorg/bodyjar/gui/AnimationStepper;";
const OBJECT: &str = "Ljava/lang/Object;";
const TIMER: &str = "java/util/Timer";
const REPEATING: i32 = 1;
const ALTERNATING: i32 = 2;
const INFINITE: i32 = -1;
/// `setDelay` counts in tenths of a second.
const DELAY_UNIT_MS: i64 = 100;

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(STEPPER, "java/util/TimerTask")
    .fields(&[field("target", OBJECT), field("app", OBJECT)])
    .methods(&[m("run", "()V", tick)])];

pub static EFFECT: Mixin = Mixin {
    fields: &[
        field("stepper", STEPPER_DESC),
        field("delay", "I"),
        field("playMode", "I"),
        field("repeatCount", "I"),
        field("position", "I"),
        field("running", "Z"),
        field("backwards", "Z"),
        field("rounds", "I"),
    ],
    methods: &[
        m("start", "()V", |a, c, s| {
            let this = recv(a, "HAnimateEffect.start")?;
            fset(c.machine(), this, "running", "Z", Value::Int(1))?;
            rewind(c, s, this)?;
            Ok(None)
        }),
        m("stop", "()V", |a, c, _| {
            stop(c.machine(), recv(a, "HAnimateEffect.stop")?)?;
            Ok(None)
        }),
        m("isAnimated", "()Z", |a, c, _| bool_field(a, c, "running")),
        m("setPosition", "(I)V", |a, c, s| {
            let this = recv(a, "HAnimateEffect.setPosition")?;
            let last = length(c, this)? - 1;
            show(c, s, this, int_arg(a, 1).clamp(0, last.max(0)))?;
            Ok(None)
        }),
        m("getPosition", "()I", |a, c, _| int_field(a, c, "position")),
        m("setRepeatCount", "(I)V", |a, c, _| {
            let this = recv(a, "HAnimateEffect.setRepeatCount")?;
            let old = fget_i32(c.machine(), this, "repeatCount")?;
            let n = checked_repeat(int_arg(a, 1))?;
            fset(c.machine(), this, "repeatCount", "I", Value::Int(n))?;
            fset(c.machine(), this, "rounds", "I", Value::Int(0))?;
            if is_a(c, this, VISIBLE)? {
                visible::changed_int(c, this, hint::REPEAT, old)?;
            }
            Ok(None)
        }),
        m("getRepeatCount", "()I", |a, c, _| int_field(a, c, "repeatCount")),
        m("setDelay", "(I)V", |a, c, s| {
            let this = recv(a, "HAnimateEffect.setDelay")?;
            fset(c.machine(), this, "delay", "I", Value::Int(int_arg(a, 1).max(1)))?;
            if is_on(c, this, "running")? {
                schedule(c.machine(), s, this)?;
            }
            Ok(None)
        }),
        m("getDelay", "()I", |a, c, _| int_field(a, c, "delay")),
        m("setPlayMode", "(I)V", |a, c, _| {
            let mode = checked_mode(int_arg(a, 1))?;
            fset(c.machine(), recv(a, "setPlayMode")?, "playMode", "I", Value::Int(mode))?;
            Ok(None)
        }),
        m("getPlayMode", "()I", |a, c, _| int_field(a, c, "playMode")),
    ],
};

pub struct Settings {
    delay: i32,
    mode: i32,
    repeat: i32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { delay: 1, mode: REPEATING, repeat: INFINITE }
    }
}

impl Settings {
    pub fn new(delay: i32, mode: i32, repeat: i32) -> Result<Settings, JavaFault> {
        let (mode, repeat) = (checked_mode(mode)?, checked_repeat(repeat)?);
        Ok(Settings { delay: delay.max(1), mode, repeat })
    }

    pub fn store(&self, machine: &mut Machine, this: JRef) -> Result<(), JavaFault> {
        for (name, v) in [("delay", self.delay), ("playMode", self.mode), ("repeatCount", self.repeat)] {
            fset(machine, this, name, "I", Value::Int(v))?;
        }
        Ok(())
    }
}

fn checked_repeat(n: i32) -> Result<i32, JavaFault> {
    if n > 0 || n == INFINITE { Ok(n) } else { Err(bad_argument(format!("repeat count {n}"))) }
}

fn checked_mode(mode: i32) -> Result<i32, JavaFault> {
    if matches!(mode, REPEATING | ALTERNATING) {
        Ok(mode)
    } else {
        Err(bad_argument(format!("play mode {mode}")))
    }
}

/// Go back to the first frame, and on from there if the effect is running.
pub fn rewind(c: &mut NativeCtx<'_>, s: &Session, this: JRef) -> Result<(), JavaFault> {
    fset(c.machine(), this, "backwards", "Z", Value::Int(0))?;
    fset(c.machine(), this, "rounds", "I", Value::Int(0))?;
    show(c, s, this, 0)?;
    if is_on(c, this, "running")? {
        schedule(c.machine(), s, this)?;
    }
    Ok(())
}

fn length(c: &mut NativeCtx<'_>, this: JRef) -> Result<i32, JavaFault> {
    if is_a(c, this, VISIBLE)? { animation::length(c, this) } else { matte::length(c.machine(), this) }
}

fn show(c: &mut NativeCtx<'_>, s: &Session, this: JRef, position: i32) -> Result<(), JavaFault> {
    let old = fget_i32(c.machine(), this, "position")?;
    if old == position {
        return Ok(());
    }
    fset(c.machine(), this, "position", "I", Value::Int(position))?;
    if is_a(c, this, VISIBLE)? {
        visible::changed_int(c, this, hint::POSITION, old)
    } else {
        matte::refresh(c.machine(), s, this)
    }
}

fn stop(machine: &mut Machine, this: JRef) -> Result<(), JavaFault> {
    fset(machine, this, "running", "Z", Value::Int(0))?;
    cancel(machine, this)
}

fn cancel(machine: &mut Machine, this: JRef) -> Result<(), JavaFault> {
    let stepper = fget_ref(machine, this, "stepper")?;
    if !stepper.is_null() {
        machine.timer_cancel_task(stepper);
        fset(machine, this, "stepper", STEPPER_DESC, Value::Ref(JRef::NULL))?;
    }
    Ok(())
}

fn schedule(machine: &mut Machine, s: &Session, this: JRef) -> Result<(), JavaFault> {
    cancel(machine, this)?;
    let app = context::current(machine, s).unwrap_or(JRef::NULL);
    let stepper = alloc(machine, STEPPER)?;
    fset(machine, stepper, "target", OBJECT, Value::Ref(this))?;
    fset(machine, stepper, "app", OBJECT, Value::Ref(app))?;
    fset(machine, this, "stepper", STEPPER_DESC, Value::Ref(stepper))?;
    let period = i64::from(fget_i32(machine, this, "delay")?) * DELAY_UNIT_MS;
    let timer = gui::singleton(machine, s, TIMER)?;
    machine.timer_schedule(timer, stepper, period, Some(period), false)
}

pub fn shutdown(machine: &mut Machine, s: &Session) {
    if let Some(timer) = gui::existing_singleton(s, TIMER) {
        machine.timer_cancel(timer);
    }
}

/// All effects share the timer, which an exception from one, such as an application's look throws,
/// would end.
fn tick(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    if let Err(e) = step(a, c, s) {
        s.log("error", "HAnimateEffect", &format!("{e:?}"));
    }
    Ok(None)
}

fn step(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Result<(), JavaFault> {
    let stepper = recv(a, "AnimationStepper.run")?;
    let this = fget_ref(c.machine(), stepper, "target")?;
    if fget_ref(c.machine(), this, "stepper")? != stepper {
        return Ok(());
    }
    let app = fget_ref(c.machine(), stepper, "app")?;
    let gone = !app.is_null() && s.context(app).is_none_or(|r| r.released);
    if gone || !is_on(c, this, "running")? {
        stop(c.machine(), this)?;
        return Ok(());
    }
    let len = length(c, this)?;
    let alternating = fget_i32(c.machine(), this, "playMode")? == ALTERNATING;
    let repeat = fget_i32(c.machine(), this, "repeatCount")?;
    let mut next = Frame {
        position: fget_i32(c.machine(), this, "position")?,
        backwards: is_on(c, this, "backwards")?,
        rounds: fget_i32(c.machine(), this, "rounds")?,
    };
    // Frames without content are passed over; a round trip finds one if there is any.
    for _ in 0..len.saturating_mul(2).max(1) {
        let Some(frame) = next.next(len, alternating, repeat) else {
            stop(c.machine(), this)?;
            return Ok(());
        };
        next = frame;
        if !matte::is_gap(c, this, next.position)? {
            break;
        }
    }
    fset(c.machine(), this, "backwards", "Z", Value::Int(next.backwards as i32))?;
    fset(c.machine(), this, "rounds", "I", Value::Int(next.rounds))?;
    show(c, s, this, next.position)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    position: i32,
    backwards: bool,
    rounds: i32,
}

impl Frame {
    /// The next frame, or `None` once all rounds are played. A round is one pass in either
    /// direction.
    fn next(self, len: i32, alternating: bool, repeat: i32) -> Option<Frame> {
        let last = (len - 1).max(0);
        if self.backwards && self.position > 0 {
            return Some(Frame { position: (self.position - 1).min(last), ..self });
        }
        if !self.backwards && self.position < last {
            return Some(Frame { position: self.position + 1, ..self });
        }
        let rounds = self.rounds.saturating_add(1);
        if repeat != INFINITE && rounds >= repeat {
            return None;
        }
        let backwards = alternating && !self.backwards;
        let position = match (alternating, backwards) {
            (false, _) => 0,
            (true, true) => (last - 1).max(0),
            (true, false) => last.min(1),
        };
        Some(Frame { position, backwards, rounds })
    }
}

#[cfg(test)]
mod tests {
    use super::Frame;

    #[test]
    fn frames_play_in_order_for_the_requested_rounds() {
        for (len, alternating, repeat, want) in [
            (3, false, -1, "0 1 2 0 1 2 0 1 2 0"),
            (3, false, 2, "0 1 2 0 1 2"),
            (3, false, 1, "0 1 2"),
            (3, true, -1, "0 1 2 1 0 1 2 1 0 1"),
            (3, true, 1, "0 1 2"),
            (3, true, 2, "0 1 2 1 0"),
            (3, true, 3, "0 1 2 1 0 1 2"),
            (2, true, 4, "0 1 0 1 0"),
            (1, true, -1, "0 0 0 0 0 0 0 0 0 0"),
            (1, false, 1, "0"),
            (0, false, 1, "0"),
        ] {
            let first = Frame { position: 0, backwards: false, rounds: 0 };
            let seen: Vec<String> =
                std::iter::successors(Some(first), |f| f.next(len, alternating, repeat))
                    .take(10)
                    .map(|f| f.position.to_string())
                    .collect();
            assert_eq!(seen.join(" "), want, "{len} {alternating} {repeat}");
        }
    }
}
