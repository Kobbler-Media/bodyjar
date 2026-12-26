//! Touch and mouse input for menus, however they were written.
//!
//! Applications that listen for the mouse get its events, and HAVi widgets get the focus and ENTER.
//! In any other menu the highlight is steered to the point with arrow keys (`steer`).

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use bdj_vm::Machine;

use crate::awt2d::geom::Rect;
use crate::session::Session;

mod gesture;
mod hit;
mod inbox;
mod menu;
pub(crate) mod mouse;
mod steer;
mod widgets;
mod worker;

use inbox::Inbox;
use worker::Worker;

/// What happened, in graphics plane coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The pointer moved, with or without a finger (or button) down.
    Move,
    /// A finger or the main button went down.
    Down,
    Up,
    /// The system took the gesture away.
    Cancel,
    SecondDown,
    /// A finished tap, from hosts that recognise gestures themselves.
    Tap,
    Popup,
    Back,
}

/// What became of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    /// The item in this rectangle was selected.
    Selected(Rect),
    /// The menu got it, or it is part of a gesture that is not finished.
    Handled,
    /// There is nothing to select at that point, or the menu did not react.
    Nothing,
    /// The menu does not show where its highlight is, so nothing was selected.
    Unsure,
    /// It took too long, and nothing was selected.
    TooSlow,
    /// A newer event or a key came first, or the menu changed.
    Cancelled,
    /// There was no such event, or it was too long ago.
    Unknown,
}

/// Access to the machine that runs the menu.
pub trait Host: Send + Sync {
    /// Run something on the machine. Returns `false` without running it when the session has ended.
    fn with(&self, run: &mut dyn FnMut(&mut Machine, &Session)) -> bool;
}

/// The pointer of a session. Events are dealt with on a thread of its own.
pub struct Pointer {
    host: Arc<dyn Host>,
    inbox: Arc<Inbox>,
    worker: Arc<Worker>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Pointer {
    pub fn new(host: Arc<dyn Host>) -> std::io::Result<Pointer> {
        let inbox = Arc::<Inbox>::default();
        let worker = Arc::<Worker>::default();
        let (h, i, w) = (Arc::clone(&host), Arc::clone(&inbox), Arc::clone(&worker));
        let thread =
            std::thread::Builder::new().name("pointer".into()).spawn(move || w.run(&*h, &i))?;
        Ok(Pointer { host, inbox, worker, thread: Mutex::new(Some(thread)) })
    }

    /// Take in an event and return at once. The number is for [`Pointer::status`]; it is never zero.
    pub fn event(&self, kind: Kind, x: i32, y: i32) -> u32 {
        let ticket = self.inbox.push(kind, (x, y));
        self.worker.call();
        ticket
    }

    pub fn status(&self, ticket: u32) -> Status {
        self.inbox.status(ticket)
    }

    /// The places known to be selectable in the menu as it is now. Where only the menu itself knows
    /// them they are learned with every tap, so there may be more.
    pub fn targets(&self) -> Vec<Rect> {
        self.worker.targets(&*self.host)
    }

    /// Stop, and wait for the thread to end unless this is it. The machine must not be locked.
    pub fn stop(&self) {
        self.close();
        let thread = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(thread) = thread.filter(|t| t.thread().id() != std::thread::current().id()) {
            let _ = thread.join();
        }
    }

    fn close(&self) {
        self.inbox.close();
        self.worker.call();
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        self.close();
    }
}
