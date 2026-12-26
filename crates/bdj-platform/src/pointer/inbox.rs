//! The events waiting for the pointer thread, and what became of the last ones.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::{Kind, Status};

/// How many results are kept.
const KEPT: usize = 64;

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub ticket: u32,
    pub kind: Kind,
    pub at: (i32, i32),
    pub time: Instant,
}

pub enum Next {
    Event(Event),
    /// The given time was reached.
    Due,
    Closed,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<Event>,
    results: VecDeque<(u32, Status)>,
    last: u32,
    closed: bool,
}

/// Passes events to the pointer thread and results back.
#[derive(Default)]
pub struct Inbox {
    state: Mutex<State>,
    news: Condvar,
}

impl Inbox {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Add an event. A move replaces one that nobody looked at yet.
    pub fn push(&self, kind: Kind, at: (i32, i32)) -> u32 {
        let mut s = self.lock();
        s.last = s.last.checked_add(1).unwrap_or(1);
        let ticket = s.last;
        if kind == Kind::Move {
            if let Some(old) = s.waiting.pop_back_if(|e| e.kind == Kind::Move) {
                s.finish(old.ticket, Status::Handled);
            }
        }
        s.waiting.push_back(Event { ticket, kind, at, time: Instant::now() });
        s.finish(ticket, Status::Pending);
        self.news.notify_all();
        ticket
    }

    /// The next event, or the moment `due` if that comes first.
    pub fn next(&self, due: Option<Instant>) -> Next {
        let mut s = self.lock();
        loop {
            if s.closed {
                return Next::Closed;
            }
            if let Some(e) = s.waiting.pop_front() {
                return Next::Event(e);
            }
            let left = due.map(|d| d.saturating_duration_since(Instant::now()));
            if left == Some(Duration::ZERO) {
                return Next::Due;
            }
            s = match left {
                Some(t) => self.news.wait_timeout(s, t).unwrap_or_else(|e| e.into_inner()).0,
                None => self.news.wait(s).unwrap_or_else(|e| e.into_inner()),
            };
        }
    }

    /// Whether something arrived that makes the event before it pointless.
    pub fn is_interrupted(&self) -> bool {
        let s = self.lock();
        s.closed || s.waiting.iter().any(|e| e.kind != Kind::Move)
    }

    pub fn finish(&self, ticket: u32, status: Status) {
        self.lock().finish(ticket, status);
    }

    pub fn status(&self, ticket: u32) -> Status {
        let s = self.lock();
        s.results.iter().find(|r| r.0 == ticket).map_or(Status::Unknown, |r| r.1)
    }

    pub fn close(&self) {
        self.lock().closed = true;
        self.news.notify_all();
    }
}

impl State {
    fn finish(&mut self, ticket: u32, status: Status) {
        match self.results.iter_mut().find(|r| r.0 == ticket) {
            Some(r) => r.1 = status,
            None => self.results.push_back((ticket, status)),
        }
        if self.results.len() > KEPT {
            self.results.pop_front();
        }
    }
}
