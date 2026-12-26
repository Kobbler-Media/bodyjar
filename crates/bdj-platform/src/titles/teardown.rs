//! Ending one app without waiting for it: every step either posts
//! something to the app's threads or looks at whether they are done.

use std::time::{Duration, Instant};

use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::thread::{ThreadId, ThreadState};
use bdj_vm::{Machine, Value, VmError};

use super::launch::RunningApp;
use super::manager::LOG;
use crate::lifecycle::call_void;
use crate::natutil;
use crate::session::Session;

pub(super) struct Patience {
    /// How long `destroyXlet` may take before its thread is interrupted.
    destroy: Duration,
    /// How long an app's own threads may outlive it before a second interrupt.
    threads: Duration,
    /// How long an interrupted thread gets before the app is abandoned.
    grace: Duration,
}

pub(super) const BETWEEN_TITLES: Patience = Patience {
    destroy: Duration::from_secs(5),
    threads: Duration::from_secs(1),
    grace: Duration::from_secs(1),
};

/// Somebody waits for the player to close.
pub(super) const AT_THE_END: Patience = Patience {
    destroy: Duration::from_secs(1),
    threads: Duration::from_millis(100),
    grace: Duration::from_millis(400),
};

enum Stage {
    /// `destroyXlet` is queued or running on the app's lifecycle thread.
    Destroying,
    /// The xlet is gone; its queues and threads are finishing.
    Draining,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Progress {
    Waiting,
    /// Every thread ended: [`Teardown::finish`] may run.
    Quiet,
    /// The threads ignore interrupts. The next title goes ahead, and
    /// the app is finished if they ever end.
    Abandoned,
}

pub(super) struct Teardown {
    pub app: RunningApp,
    stage: Stage,
    since: Instant,
    interrupted: bool,
    lifecycle_thread: Option<ThreadId>,
}

impl Teardown {
    pub fn begin(machine: &mut Machine, session: &Session, app: RunningApp) -> Teardown {
        session.drop_ue_items(|item| item.context == app.context);

        let proxy = session.context(app.context).and_then(|c| c.proxy);
        if let Some(proxy) = proxy {
            for (method, desc, args) in [
                ("stop", "(Z)V", &[Value::Int(1)][..]),
                ("close", "()V", &[]),
            ] {
                log_failure(session, &app, method, call_void(machine, proxy, method, desc, args));
            }
        }
        Teardown {
            lifecycle_thread: proxy.and_then(|proxy| thread_of(machine, proxy)),
            app,
            stage: Stage::Destroying,
            since: Instant::now(),
            interrupted: false,
        }
    }

    pub fn poll(
        &mut self,
        machine: &mut Machine,
        session: &Session,
        patience: &Patience,
    ) -> Progress {
        if let Stage::Destroying = self.stage {
            let running = self
                .lifecycle_thread
                .and_then(|id| machine.thread_table().get(id))
                .is_some_and(|thread| !thread.is_terminated());
            if running {
                return self.wait(machine, session, patience.destroy, patience.grace);
            }
            self.drain(machine, session);
        }
        if self.live_threads(machine, session).is_empty() {
            Progress::Quiet
        } else {
            self.wait(machine, session, patience.threads, patience.grace)
        }
    }

    fn wait(
        &mut self,
        machine: &mut Machine,
        session: &Session,
        limit: Duration,
        grace: Duration,
    ) -> Progress {
        let elapsed = self.since.elapsed();
        if elapsed < limit {
            return Progress::Waiting;
        }
        if !self.interrupted {
            self.interrupted = true;
            self.interrupt(machine, session, &[]);
        }
        if elapsed < limit + grace {
            Progress::Waiting
        } else {
            Progress::Abandoned
        }
    }

    fn drain(&mut self, machine: &mut Machine, session: &Session) {
        self.stage = Stage::Draining;
        self.since = Instant::now();
        self.interrupted = false;
        let mut queue_threads = Vec::new();
        if let Some(context) = session.context(self.app.context) {
            for queue in
                [context.callback_q, context.awt_q, context.user_q, context.media_q]
            {
                queue_threads.extend(thread_of(machine, queue));
                let result = call_void(machine, queue, "close", "()V", &[]);
                log_failure(session, &self.app, "queue stop", result);
            }
        }
        self.disconnect(machine, session);
        // The queues still deliver what was posted before they stopped.
        self.interrupt(machine, session, &queue_threads);
    }

    /// Cut the app off from the platform: its timers, players and
    /// listeners.
    fn disconnect(&self, machine: &mut Machine, session: &Session) {
        for timer in session.take_app_timers(self.app.context) {
            machine.timer_cancel(timer);
        }
        for player in session.players() {
            if session.owner_of(player) == Some(self.app.context) {
                close_player(machine, session, player);
            }
        }
        session.purge_app(self.app.context);
    }

    pub fn abandon(&self, machine: &mut Machine, session: &Session) {
        session.log(
            "error",
            LOG,
            &format!("{} does not stop: continuing without it", self.app.name()),
        );
        self.disconnect(machine, session);
        session.abandon_context(self.app.context);
    }

    /// Release the context and everything it keeps alive. All of the
    /// app's threads have ended, so nothing here waits.
    pub fn finish(self, machine: &mut Machine, session: &Session) {
        self.disconnect(machine, session);
        let result = crate::app::context::release(machine, session, self.app.context);
        log_failure(session, &self.app, "release", result);
        machine.close_scope(self.app.scope);
        session.log("info", LOG, &format!("{} released", self.app.name()));
    }

    /// The app's running threads: those in its group, and those it put
    /// in a group of its own making but that run its code.
    fn live_threads(&self, machine: &mut Machine, session: &Session) -> Vec<ThreadId> {
        let Some(context) = session.context(self.app.context) else {
            return Vec::new();
        };
        let records = machine.thread_table().live_records();
        records
            .iter()
            .filter(|t| !t.is_terminated() && t.state() != ThreadState::New)
            .filter(|t| {
                t.group() == context.group_name
                    || t.object().is_some_and(|thread| self.runs_app_code(machine, thread))
            })
            .map(|t| t.id())
            .collect()
    }

    fn runs_app_code(&self, machine: &mut Machine, thread: JRef) -> bool {
        let target = natutil::fget_ref(machine, thread, "target").unwrap_or(JRef::NULL);
        self.app.scope != ScopeId::ROOT
            && [thread, target].into_iter().any(|object| {
                !object.is_null()
                    && machine
                        .runtime_class(object)
                        .is_ok_and(|class| class.scope == self.app.scope)
            })
    }

    fn interrupt(&self, machine: &mut Machine, session: &Session, spared: &[ThreadId]) {
        let table = machine.thread_table();
        for id in self.live_threads(machine, session) {
            if !spared.contains(&id) {
                if let Some(thread) = table.get(id) {
                    machine.interrupt(&thread);
                }
            }
        }
    }
}

/// Close a player for its owner. The listeners go first, so no app code
/// runs on the pump's thread.
pub(super) fn close_player(machine: &mut Machine, session: &Session, player: JRef) {
    for listener in session.listeners(machine, player) {
        session.remove_listener(player, listener);
    }
    if let Err(e) = call_void(machine, player, "close", "()V", &[]) {
        session.log("error", LOG, &format!("closing a player failed: {e}"));
    }
    session.unregister_player(player);
}

fn thread_of(machine: &mut Machine, holder: JRef) -> Option<ThreadId> {
    let thread = natutil::fget_ref(machine, holder, "thread").ok()?;
    let id = natutil::fget_i64(machine, thread, "tid").ok()?;
    Some(ThreadId(id as u64))
}

fn log_failure(session: &Session, app: &RunningApp, step: &str, result: Result<(), VmError>) {
    if let Err(e) = result {
        session.log("error", LOG, &format!("{}: {step} failed: {e}", app.name()));
    }
}
