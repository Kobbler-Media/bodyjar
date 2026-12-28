//! Deals with events one by one.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use bdj_vm::{JavaFault, Machine};

use crate::awt2d::geom::Rect;
use crate::gui::plane::Plane;
use crate::gui::{focus, GuiState};
use crate::session::Session;

use super::gesture::{Act, Gestures};
use super::inbox::{Event, Inbox, Next};
use super::menu::{self, Menu};
use super::steer::{Key, Outcome, Steering};
use super::{hit, mouse, widgets, Host, Kind, Status};

/// How far the mouse may move between pressing and releasing for a click.
const CLICK: i32 = 40;

/// How long a user waits for a tap at most. The highlight then stays where it is.
const PATIENCE: Duration = Duration::from_secs(8);

/// What the pointer thread shares with the host's.
pub struct Worker {
    epoch: Instant,
    plane: OnceLock<Arc<Plane>>,
    steering: Mutex<Option<Learned>>,
}

struct Learned {
    steering: Steering,
    /// How many keys the menu had by the end of the last event. More since then are somebody else's.
    keys: u64,
}

impl Default for Worker {
    fn default() -> Worker {
        Worker { epoch: Instant::now(), plane: OnceLock::new(), steering: Mutex::default() }
    }
}

enum Press {
    Gesture,
    /// The application hears the mouse; the button went down here.
    Mouse((i32, i32)),
}

impl Worker {
    /// Make the pointer thread look for news.
    pub fn call(&self) {
        if let Some(plane) = self.plane.get() {
            plane.watch().call();
        }
    }

    /// Deal with events until the inbox closes.
    pub fn run(&self, host: &dyn Host, inbox: &Inbox) {
        let mut gestures = Gestures::default();
        let mut press = Press::Gesture;
        let mut down = 0;
        loop {
            let due = gestures.due().map(|t| self.epoch + Duration::from_millis(t));
            match inbox.next(due) {
                Next::Closed => return,
                Next::Due => {
                    let status = match gestures.tick(self.millis(Instant::now())) {
                        Some(act) => self.act(host, inbox, act),
                        None => continue,
                    };
                    inbox.finish(down, status);
                }
                Next::Event(e) => {
                    let mut status = self.for_mouse(host, &mut press, !gestures.is_idle(), e);
                    if status.is_none() {
                        if e.kind == Kind::Down {
                            down = e.ticket;
                        }
                        status = Some(Status::Handled);
                        for act in gestures.feed(e.kind, e.at, self.millis(e.time)) {
                            status = Some(self.act(host, inbox, act));
                        }
                    }
                    inbox.finish(e.ticket, status.unwrap_or(Status::Handled));
                }
            }
        }
    }

    fn millis(&self, at: Instant) -> u64 {
        at.saturating_duration_since(self.epoch).as_millis() as u64
    }

    /// Pass an event on to an application that listens for the mouse; `None` when none does.
    fn for_mouse(&self, host: &dyn Host, press: &mut Press, is_down: bool, e: Event) -> Option<Status> {
        let mut heard = false;
        let is_open = run(host, &mut |machine, session| {
            heard = match (e.kind, &*press) {
                (Kind::Move, Press::Mouse(_)) => mouse::moved(machine, session, e.at)?,
                // With a finger down this is a swipe.
                (Kind::Move, Press::Gesture) if is_down => false,
                (Kind::Move, Press::Gesture) => {
                    widgets::hover(machine, session, e.at)?;
                    mouse::moved(machine, session, e.at)?
                }
                (Kind::Down | Kind::Tap, _) if mouse::is_heard(machine, session, e.at) => {
                    widgets::hover(machine, session, e.at)?;
                    mouse::moved(machine, session, e.at)?;
                    mouse::pressed(machine, session)?;
                    if e.kind == Kind::Tap {
                        mouse::released(machine, session)?;
                        mouse::clicked(machine, session)?;
                    } else {
                        *press = Press::Mouse(e.at);
                    }
                    true
                }
                (Kind::Up | Kind::Cancel, Press::Mouse(from)) => {
                    let near = (e.at.0 - from.0).abs().max((e.at.1 - from.1).abs()) <= CLICK;
                    mouse::released(machine, session)?;
                    if near && e.kind == Kind::Up {
                        mouse::clicked(machine, session)?;
                    }
                    *press = Press::Gesture;
                    true
                }
                _ => false,
            };
            Ok(())
        });
        match (is_open, heard) {
            (false, _) => Some(Status::Cancelled),
            (true, heard) => heard.then_some(Status::Handled),
        }
    }

    fn act(&self, host: &dyn Host, inbox: &Inbox, act: Act) -> Status {
        match act {
            Act::Scroll(key) => {
                if menu::press(host, key) { Status::Handled } else { Status::Cancelled }
            }
            // Players have no key for going back. Popup menus and the pages of a disc menu close
            // with the popup key.
            Act::Popup | Act::Back => self.steer(host, inbox, Instant::now() + PATIENCE, |steering, menu| {
                let reacted = steering.poke(menu, Key::Popup)?;
                Ok(if reacted { Status::Handled } else { Status::Nothing })
            }),
            Act::Tap(at) => self.tap(host, inbox, at),
        }
    }

    fn tap(&self, host: &dyn Host, inbox: &Inbox, at: (i32, i32)) -> Status {
        let end = Instant::now() + PATIENCE;
        let mut found = widgets::Hit::NoWidgets;
        let is_open = run(host, &mut |machine, session| {
            found = widgets::at(machine, session, at);
            if let widgets::Hit::Widget(c, _) = found {
                focus::request_focus(machine, session, c)?;
            }
            Ok(())
        });
        match found {
            _ if !is_open => Status::Cancelled,
            widgets::Hit::Widget(_, rect) if menu::press(host, Key::Enter) => Status::Selected(rect),
            widgets::Hit::Widget(..) => Status::Cancelled,
            widgets::Hit::Beside => Status::Nothing,
            widgets::Hit::NoWidgets => self.steer(host, inbox, end, |steering, menu| {
                Ok(match steering.tap(menu, at)? {
                    Outcome::Selected(rect) => Status::Selected(rect),
                    Outcome::Turned => Status::Handled,
                    Outcome::Nothing => Status::Nothing,
                    Outcome::Unsure => Status::Unsure,
                    Outcome::TooSlow => Status::TooSlow,
                })
            }),
        }
    }

    fn steer(
        &self,
        host: &dyn Host,
        inbox: &Inbox,
        end: Instant,
        job: impl FnOnce(&mut Steering, &mut Menu) -> Result<Status, super::steer::Cancelled>,
    ) -> Status {
        let Some(plane) = self.plane(host) else { return Status::Cancelled };
        let is_current = || !inbox.is_interrupted();
        let mut menu = Menu::new(host, plane, self.epoch.elapsed(), &is_current, end);
        let mut steering = self.steering();
        let learned = steering.get_or_insert_with(|| {
            let bounds = plane.bounds();
            plane.watch().start(bounds);
            Learned { steering: Steering::new(bounds.width(), bounds.height()), keys: menu.keys() }
        });
        if learned.keys != menu.keys() {
            learned.steering.was_overtaken();
        }
        let ended = job(&mut learned.steering, &mut menu);
        learned.keys = menu.keys();
        ended.unwrap_or(if menu.is_over() { Status::TooSlow } else { Status::Cancelled })
    }

    fn steering(&self) -> MutexGuard<'_, Option<Learned>> {
        self.steering.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn plane(&self, host: &dyn Host) -> Option<&Arc<Plane>> {
        if self.plane.get().is_none() {
            host.with(&mut |_, session| {
                let _ = self.plane.set(GuiState::lock(session).plane());
            });
        }
        self.plane.get()
    }

    /// Where something can be selected now. Empty while a tap is being dealt with.
    pub fn targets(&self, host: &dyn Host) -> Vec<Rect> {
        let Some(plane) = self.plane(host) else { return Vec::new() };
        let centre = (plane.bounds().width() / 2, plane.bounds().height() / 2);
        let mut found = Vec::new();
        run(host, &mut |machine, session| {
            let components = hit::scene_components(machine, session, centre);
            for c in components.into_iter().skip(1) {
                if mouse::listens(machine, c) {
                    found.push(crate::awt::component::visible_bounds(machine, c).1);
                }
            }
            if found.is_empty() {
                found = widgets::all(machine, session, centre);
            }
            Ok(())
        });
        if found.len() > 1 {
            return found;
        }
        let Ok(mut steering) = self.steering.try_lock() else { return Vec::new() };
        let mut menu = Menu::new(host, plane, self.epoch.elapsed(), &|| true, Instant::now() + PATIENCE);
        steering.as_mut().map(|l| l.steering.targets(&mut menu)).unwrap_or_default()
    }
}

/// Run something on the machine and log what goes wrong.
fn run(
    host: &dyn Host,
    job: &mut dyn FnMut(&mut Machine, &Session) -> Result<(), JavaFault>,
) -> bool {
    host.with(&mut |machine, session| {
        if let Err(e) = job(machine, session) {
            session.log("error", "pointer", &format!("pointer event failed: {e}"));
        }
    })
}
