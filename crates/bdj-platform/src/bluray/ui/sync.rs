//! `SyncFrameAccurateAnimation`: frames the application draws ahead, shown at exact times.

use std::time::Duration;

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::{graphics, image};
use crate::awt2d::geom::Rect;
use crate::bean::{illegal, non_null};
use crate::gui::gstate::GState;
use crate::gui::pixels::Pixels;
use crate::gui::queue;
use crate::jmf;
use crate::natutil::{self, alloc, fget_i32, fget_ref, int_arg, long_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, stat, ClassDef, Ret};

use super::animation::{self, player_of, ANIMATION};
use super::buffers::Buffers;
use super::player::Show;
use super::params;

pub const SYNC: &str = "org/bluray/ui/SyncFrameAccurateAnimation";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(SYNC, ANIMATION).methods(&[
    stat(
        "getInstance",
        "(Ljava/awt/Dimension;ILorg/bluray/ui/AnimationParameters;)Lorg/bluray/ui/SyncFrameAccurateAnimation;",
        new_instance,
    ),
    m("startDrawing", "(J)Ljava/awt/Graphics2D;", start_drawing),
    m("finishDrawing", "(J)Z", finish_drawing),
    // A buffer starts out as the previous frame, so the update areas add nothing.
    m("finishDrawing", "(J[Ljava/awt/Rectangle;)Z", finish_drawing),
    m("getAnimationFrameTime", "(J)Ljavax/media/Time;", frame_time),
    m("paint", "(Ljava/awt/Graphics;)V", paint),
])];

fn new_instance(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (size, count, from) = (non_null(a, 0)?, int_arg(a, 1), non_null(a, 2)?);
    if count < 1 {
        return Err(illegal("no frame buffers"));
    }
    if !matches!(fget_i32(c.machine(), from, "scaleFactor")?, 1 | 2) {
        return Err(illegal("the scale factor is neither 1 nor 2"));
    }
    params::check_repeats(c, from, count as usize)?;
    let (w, h) = (fget_i32(c.machine(), size, "width")?, fget_i32(c.machine(), size, "height")?);
    let repeats = params::repeats(c, from)?;
    let this = alloc(c.machine(), SYNC)?;
    let show = Show::Drawn(Buffers::new((w, h), count as usize, &repeats));
    animation::init(c, s, this, from, show)?;
    animation::set_size(c, this, size, from)?;
    Ok(Some(Value::Ref(this)))
}

/// What to do about a `startDrawing` call.
enum Start {
    Wait,
    Late,
    Draw(std::sync::Arc<Pixels>),
    Refused,
}

fn start_drawing(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let null = Ok(Some(Value::Ref(bdj_vm::mem::JRef::NULL)));
    let frame = long_arg(a, 1);
    let Some(p) = player_of(c.machine(), s, recv(a, "startDrawing")?)? else { return null };
    let run = p.run();
    loop {
        let next = {
            let mut st = p.lock();
            let (tick, playing) = (st.ticks(), st.is_playing() && st.has_started());
            let ended = st.run() != run;
            let Show::Drawn(b) = &mut st.show else { return null };
            if ended || (playing && b.frame_at(tick) > frame) {
                Start::Late
            } else if b.is_too_early(frame, if playing { tick } else { 0 }) {
                Start::Wait
            } else {
                b.begin(frame).map_or(Start::Refused, Start::Draw)
            }
        };
        match next {
            Start::Late => return null,
            Start::Refused => return Err(illegal("frame number out of order")),
            Start::Draw(pixels) => {
                let area = pixels.snapshot().map_or(Rect::default(), |r| r.bounds());
                let state = GState::new(pixels, false, (0, 0), area);
                return Ok(Some(Value::Ref(graphics::new_for_image(c.machine(), s, state)?)));
            }
            Start::Wait if !p.playing() => return null,
            Start::Wait => p.block(c.machine(), |st| {
                let Show::Drawn(b) = &st.show else { return None };
                let wait = st.is_playing() && st.run() == run && b.is_too_early(frame, st.ticks());
                wait.then_some(Duration::from_secs(1))
            }),
        }
    }
}

fn finish_drawing(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let frame = long_arg(a, 1);
    let Some(p) = player_of(c.machine(), s, recv(a, "finishDrawing")?)? else {
        return Ok(Some(Value::Int(0)));
    };
    let mut st = p.lock();
    let tick = st.ticks();
    let stopped = !st.is_playing();
    let Show::Drawn(b) = &mut st.show else { return Ok(Some(Value::Int(0))) };
    if !b.finish(frame) {
        // Stopping the animation abandons the frame being drawn.
        return if stopped && !b.is_drawing() { Ok(Some(Value::Int(0))) } else { Err(illegal("this frame is not being drawn")) };
    }
    let in_time = stopped || b.frame_at(tick) <= frame;
    Ok(Some(Value::Int(in_time as i32)))
}

fn frame_time(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let frame = long_arg(a, 1);
    let nanos = player_of(c.machine(), s, recv(a, "getAnimationFrameTime")?)?.and_then(|p| {
        let tick = match &p.lock().show {
            Show::Drawn(b) => b.tick_of(frame),
            _ => 0,
        };
        p.media_time_of(tick)
    });
    let Some(nanos) = nanos else {
        return Err(JavaFault::IllegalStateException { what: "the animation has not started".into() });
    };
    let t = alloc(c.machine(), jmf::TIME)?;
    natutil::call_void(c, t, "<init>", "(J)V", &[Value::Long(nanos)])?;
    Ok(Some(Value::Ref(t)))
}

fn paint(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g) = (recv(a, "SyncFrameAccurateAnimation.paint")?, ref_arg(a, 1));
    let Some(p) = player_of(c.machine(), s, this)? else { return Ok(None) };
    let picture = match &p.lock().show {
        Show::Drawn(b) => b.shown(),
        _ => return Ok(None),
    };
    let params = fget_ref(c.machine(), this, "params")?;
    let scale = fget_i32(c.machine(), params, "scaleFactor")?;
    let (w, h) = (picture.width.saturating_mul(scale), picture.height.saturating_mul(scale));
    let img = image::new_from_raster(c.machine(), s, picture)?;
    let args =
        [Value::Ref(img), Value::Int(0), Value::Int(0), Value::Int(w), Value::Int(h), Value::Ref(this)];
    queue::call_void(c.machine(), g, "drawImage", "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z", &args)?;
    Ok(None)
}
