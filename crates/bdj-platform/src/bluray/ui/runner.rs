//! The thread that plays one animation and puts its frames on the plane.

use std::sync::Arc;
use std::time::Duration;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::{component, image, list};
use crate::awt2d::blit::{draw_image, ImageDraw};
use crate::awt2d::composite::{Composite, Rule};
use crate::awt2d::geom::Rect;
use crate::awt2d::raster::Raster;
use crate::bluray::nav;
use crate::gui::pixels::Content;
use crate::gui::plane::Plane;
use crate::gui::{queue, GuiState};
use crate::natutil::{self, alloc, fget_i32, fget_i64, fget_ref, fset, recv};
use crate::session::Session;
use crate::table::{field, m, ClassDef, Ret};

use super::animation::player_of;
use super::player::{Player, Show, State};

const RUNNER: &str = "org/bodyjar/gui/AnimationRunner";
const THREAD: &str = "java/lang/Thread";
/// How often the media time is checked while waiting for a start time.
const POLL: Duration = Duration::from_millis(5);

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(RUNNER, "java/lang/Object")
    .implements(&["java/lang/Runnable"])
    .fields(&[field("animation", "Ljava/awt/Component;"), field("run", "J")])
    .methods(&[m("run", "()V", run)])];

/// Play the animation's current run on a new daemon thread of the calling application.
pub fn launch(c: &mut NativeCtx<'_>, s: &Session, animation: JRef) -> Result<(), JavaFault> {
    let Some(p) = player_of(c.machine(), s, animation)?.filter(|p| p.playing()) else { return Ok(()) };
    let machine = c.machine();
    let runner = alloc(machine, RUNNER)?;
    fset(machine, runner, "animation", "Ljava/awt/Component;", Value::Ref(animation))?;
    fset(machine, runner, "run", "J", Value::Long(p.run() as i64))?;
    let name = machine.new_string_obj("FrameAccurateAnimation")?;
    let params = fget_ref(machine, animation, "params")?;
    let priority = fget_i32(machine, params, "threadPriority")?.clamp(1, 10);
    let thread = alloc(machine, THREAD)?;
    let args = [Value::Ref(runner), Value::Ref(name)];
    queue::call_void(machine, thread, "<init>", "(Ljava/lang/Runnable;Ljava/lang/String;)V", &args)?;
    queue::call_void(machine, thread, "setDaemon", "(Z)V", &[Value::Int(1)])?;
    queue::call_void(machine, thread, "setPriority", "(I)V", &[Value::Int(priority)])?;
    fset(machine, animation, "thread", "Ljava/lang/Thread;", Value::Ref(thread))?;
    queue::call_void(machine, thread, "start", "()V", &[])
}

fn run(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "AnimationRunner.run")?;
    let animation = fget_ref(c.machine(), this, "animation")?;
    let run = fget_i64(c.machine(), this, "run")? as u64;
    let Some(p) = player_of(c.machine(), s, animation)? else { return Ok(None) };
    let played = play(c, s, animation, &p, run);
    if p.finish(run) {
        fset(c.machine(), animation, "running", "Z", Value::Int(0))?;
    }
    played.map(|()| None)
}

/// The playback position in ms; `None` when no disc is open.
fn media_ms(s: &Session) -> Option<i64> {
    let nav = nav(s)?;
    let ms = nav.lock().unwrap_or_else(|e| e.into_inner()).tell_time();
    Some(ms)
}

fn play(
    c: &mut NativeCtx<'_>,
    s: &Session,
    animation: JRef,
    p: &Arc<Player>,
    run: u64,
) -> Result<(), JavaFault> {
    loop {
        let Some(window) = p.if_running(run, |st| st.window) else { return Ok(()) };
        let (Some((from, _)), Some(now)) = (window, media_ms(s)) else { break };
        if now >= from {
            break;
        }
        p.sleep(c.machine(), run, std::time::Instant::now() + POLL);
    }
    p.start_clock(run, media_ms(s).unwrap_or(0));
    loop {
        if !show(c, s, animation, p, run)? {
            return Ok(());
        }
        let Some(passed) = p.next_tick(c.machine(), run) else { return Ok(()) };
        let more = p.if_running(run, |st| {
            let Show::Images(q) = &mut st.show else { return true };
            let Err(excess) = q.advance(passed) else { return true };
            st.take_back(excess);
            false
        });
        if more == Some(false) {
            // Late ticks may have jumped to the last image without showing it.
            show(c, s, animation, p, run)?;
        }
        let stop = p.if_running(run, |st| st.window).flatten().map(|(_, to)| to);
        let over = stop.is_some_and(|to| media_ms(s).is_some_and(|now| now >= to));
        if more != Some(true) || over {
            return Ok(());
        }
    }
}

/// Put the current frame on the plane; false when the run has ended.
fn show(
    c: &mut NativeCtx<'_>,
    s: &Session,
    animation: JRef,
    p: &Player,
    run: u64,
) -> Result<bool, JavaFault> {
    let what = p.if_running(run, |st| match &st.show {
        Show::Paint => (true, None),
        Show::Images(q) => (false, Some(q.position())),
        Show::Drawn(_) => (false, None),
    });
    let Some((paint, position)) = what else { return Ok(false) };
    if paint {
        call_paint(c, s, animation)?;
        return Ok(true);
    }
    let picture = match position {
        None => None,
        Some(at) => {
            let img = list::items(c.machine(), animation, "images").get(at).copied();
            let Some(img) = img else { return Ok(false) };
            image::drawable(c, s, img)?
        }
    };
    let plane = GuiState::lock(s).plane();
    let target = Target::of(c.machine(), s, animation, &plane)?;
    let touched = p.if_running(run, |st| target.show(st, picture, &plane));
    let Some(touched) = touched else { return Ok(false) };
    if !touched.is_empty() {
        plane.touch(touched);
        plane.present();
    }
    Ok(true)
}

fn call_paint(c: &mut NativeCtx<'_>, s: &Session, animation: JRef) -> Result<(), JavaFault> {
    let g = c.call_method(animation, "getGraphics", "()Ljava/awt/Graphics;", &[])?;
    let Value::Ref(g) = g else { return Ok(()) };
    if g.is_null() {
        return Ok(());
    }
    let painted = natutil::call_void(c, animation, "paint", "(Ljava/awt/Graphics;)V", &[Value::Ref(g)]);
    crate::awt::graphics::dispose_object(c.machine(), s, g)?;
    painted?;
    crate::gui::sync(s);
    Ok(())
}

/// Where an animation's frames go.
struct Target {
    origin: (i32, i32),
    clip: Rect,
    scale: i32,
}

impl Target {
    /// An animation outside any container draws at its own position; one inside a container
    /// draws only while showing.
    fn of(machine: &mut Machine, s: &Session, animation: JRef, plane: &Plane) -> Result<Target, JavaFault> {
        let (origin, visible) = component::visible_bounds(machine, animation);
        let shown = if component::parent(machine, animation).is_some() {
            component::is_showing(machine, s, animation)
        } else {
            component::is_visible(machine, animation)
        };
        let params = fget_ref(machine, animation, "params")?;
        let scale = fget_i32(machine, params, "scaleFactor")?;
        let clip = if shown { visible.intersect(plane.bounds()) } else { Rect::default() };
        Ok(Target { origin, clip, scale })
    }

    /// Copy the frame due now to the plane and return the area that changed.
    fn show(&self, st: &mut State, picture: Option<Raster>, plane: &Plane) -> Rect {
        let tick = st.ticks();
        let picture = match &mut st.show {
            Show::Drawn(b) => b.take_due(tick),
            _ => picture,
        };
        let Some(src) = picture.filter(|_| !self.clip.is_empty()) else { return Rect::default() };
        let (w, h) = (src.width.saturating_mul(self.scale), src.height.saturating_mul(self.scale));
        let op = ImageDraw {
            dst: Rect::xywh(self.origin.0, self.origin.1, w, h),
            src: src.bounds(),
            flip_x: false,
            flip_y: false,
            background: None,
            composite: Composite { rule: Rule::Src, alpha: 1.0 },
            smooth: false,
        };
        match &mut *plane.screen().lock() {
            Content::Ready(screen) => draw_image(screen, self.clip, &src, &op),
            _ => Rect::default(),
        }
    }
}
