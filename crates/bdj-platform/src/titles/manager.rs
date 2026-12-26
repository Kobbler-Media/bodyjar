//! The title state machine: one request at a time, from reading the disc
//! through stopping the old apps to starting the new ones.

use std::sync::Arc;
use std::time::Duration;

use bdj_vm::mem::JRef;
use bdj_vm::Machine;

use super::events::{notify, TitleEvent};
use super::launch::{launch, RunningApp};
use super::prepare::{BdjTitle, Destination, PrepareJob, Prepared};
use super::request::TitleRequest;
use super::source::TitleSource;
use super::teardown::{close_player, Patience, Progress, Teardown, AT_THE_END, BETWEEN_TITLES};
use crate::bluray::ti::publish_title;
use crate::session::Session;
use crate::{gui, lifecycle, natutil};

pub(super) const LOG: &str = "bdj-platform/titles";

const SHUTDOWN_POLL: Duration = Duration::from_millis(5);
const STATE_INVALID: i32 = 8;

enum Next {
    Launch(Box<BdjTitle>),
    Host(i32),
    Stopped { destroy: bool },
    Failed(String),
}

enum Phase {
    Idle,
    Preparing(PrepareJob),
    Stopping(Next),
}

/// One running app, as a host or a test sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppStatus {
    /// The app's initial class, in dotted form.
    pub xlet_class: String,
    pub oid: u32,
    pub aid: u32,
    pub context: JRef,
    /// The app's lifecycle state ([`lifecycle::state_name`]).
    pub state: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitleStatus {
    /// The running BD-J title.
    pub title: Option<i32>,
    pub switching: bool,
    /// The apps of the title, in load order.
    pub apps: Vec<AppStatus>,
    /// Apps that would not stop and were left behind.
    pub abandoned: usize,
}

/// Runs a disc's titles for one session.
pub struct TitleManager {
    source: Arc<dyn TitleSource>,
    phase: Phase,
    title: Option<i32>,
    apps: Vec<RunningApp>,
    leaving: Vec<Teardown>,
    abandoned: Vec<Teardown>,
    autostart_player: Option<JRef>,
    host_title: Option<i32>,
    failed: bool,
}

impl TitleManager {
    /// Take over `session`'s title requests, for the disc in `source`.
    pub fn attach(session: &Session, source: Arc<dyn TitleSource>) -> TitleManager {
        session.attach_titles(source.index().titles.len() as i32);
        TitleManager {
            source,
            phase: Phase::Idle,
            title: None,
            apps: Vec::new(),
            leaving: Vec::new(),
            abandoned: Vec::new(),
            autostart_player: None,
            host_title: None,
            failed: false,
        }
    }

    /// Advance as far as possible without waiting for a disc read or an
    /// app. Call it from the session's pump.
    pub fn poll(&mut self, machine: &mut Machine, session: &Session) {
        machine.local_frame(|machine| {
            self.finish_abandoned(machine, session);
            self.report_states(machine, session);
            for _ in 0..session.take_superseded_titles() {
                notify(machine, session, TitleEvent::Interrupted);
            }
            while self.step(machine, session) {}
        });
    }

    /// One transition; `false` when there is nothing left to do now.
    fn step(&mut self, machine: &mut Machine, session: &Session) -> bool {
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Idle => match session.next_title_request() {
                None => return false,
                Some(TitleRequest::Start { title, restart }) => {
                    // Title-bound apps never outlive their own title.
                    let restart = restart || self.title != Some(title);
                    let running = self.apps.iter().map(|app| app.key.clone()).collect();
                    session.log("info", LOG, &format!("title {title} requested"));
                    self.phase = Phase::Preparing(PrepareJob::spawn(
                        &self.source,
                        title,
                        restart,
                        running,
                    ));
                }
                Some(TitleRequest::Stop { destroy }) => {
                    self.stop_apps(machine, session, &[]);
                    self.phase = Phase::Stopping(Next::Stopped { destroy });
                }
            },
            Phase::Preparing(_) if session.title_request_pending() => {
                notify(machine, session, TitleEvent::Interrupted);
            }
            Phase::Preparing(job) => match job.poll() {
                None => {
                    self.phase = Phase::Preparing(job);
                    return false;
                }
                Some(Ok(prepared)) => self.leave_title(machine, session, prepared),
                Some(Err(e)) => {
                    self.stop_apps(machine, session, &[]);
                    self.phase = Phase::Stopping(Next::Failed(e));
                }
            },
            Phase::Stopping(next) => {
                if !self.apps_stopped(machine, session, &BETWEEN_TITLES) {
                    self.phase = Phase::Stopping(next);
                    return false;
                }
                self.enter(machine, session, next);
            }
        }
        true
    }

    fn leave_title(&mut self, machine: &mut Machine, session: &Session, prepared: Prepared) {
        for note in &prepared.notes {
            session.log("warn", LOG, note);
        }
        let next = match prepared.destination {
            Destination::Hdmv(title) => {
                self.stop_apps(machine, session, &[]);
                Next::Host(title)
            }
            Destination::Bdj(title) => {
                let survivors: Vec<_> = title
                    .apps
                    .iter()
                    .filter(|app| app.survives)
                    .map(|app| app.key.clone())
                    .collect();
                self.stop_apps(machine, session, &survivors);
                Next::Launch(title)
            }
        };
        self.phase = Phase::Stopping(next);
    }

    fn stop_apps(
        &mut self,
        machine: &mut Machine,
        session: &Session,
        survivors: &[super::prepare::AppKey],
    ) {
        let (stay, leave): (Vec<_>, Vec<_>) = std::mem::take(&mut self.apps)
            .into_iter()
            .partition(|app| survivors.contains(&app.key));
        self.apps = stay;
        for app in leave {
            session.log("info", LOG, &format!("stopping {}", app.name()));
            self.leaving.push(Teardown::begin(machine, session, app));
        }
    }

    /// Advance the teardowns; once none is waiting, release what they
    /// leave behind and report `true`.
    fn apps_stopped(
        &mut self,
        machine: &mut Machine,
        session: &Session,
        patience: &Patience,
    ) -> bool {
        let progress: Vec<Progress> = self
            .leaving
            .iter_mut()
            .map(|teardown| teardown.poll(machine, session, patience))
            .collect();
        if progress.contains(&Progress::Waiting) {
            return false;
        }
        if let Some(player) = self.autostart_player.take() {
            close_player(machine, session, player);
            session.release(player);
        }
        if self.apps.is_empty() {
            for player in session.players() {
                close_player(machine, session, player);
            }
            session.purge_all_apps();
            session.set_status(machine, None);
            gui::shutdown(session);
        } else {
            self.dispose_dead_scenes(machine, session);
        }
        for (teardown, progress) in std::mem::take(&mut self.leaving).into_iter().zip(progress) {
            if progress == Progress::Quiet {
                teardown.finish(machine, session);
            } else {
                teardown.abandon(machine, session);
                self.abandoned.push(teardown);
            }
        }
        true
    }

    fn dispose_dead_scenes(&self, machine: &mut Machine, session: &Session) {
        let scenes = gui::GuiState::lock(session).scenes().to_vec();
        for entry in scenes {
            if self.apps.iter().any(|app| Some(app.context) == entry.context) {
                continue;
            }
            if let Err(e) = crate::havi::scene::dispose(machine, session, entry.scene) {
                session.log("error", LOG, &format!("a scene was not disposed: {e}"));
            }
        }
    }

    fn enter(&mut self, machine: &mut Machine, session: &Session, next: Next) {
        self.title = None;
        let superseded = session.title_request_pending();
        match next {
            Next::Launch(_) | Next::Host(_) if superseded => {
                notify(machine, session, TitleEvent::Interrupted);
            }
            Next::Launch(title) => {
                let number = title.title;
                session.log("info", LOG, &format!("title {number}: starting its apps"));
                self.title = Some(number);
                let launched = launch(machine, session, *title, &mut self.apps);
                self.autostart_player = launched.player;
                for app in launched.broken {
                    self.abandoned.push(Teardown::begin(machine, session, app));
                }
                notify(machine, session, TitleEvent::Started);
            }
            Next::Host(title) => {
                session.log("info", LOG, &format!("title {title} is the host's to play"));
                self.host_title = Some(title);
                let nav = session.primary_nav().and_then(|h| session.navigator(h).ok());
                if let Some(nav) = nav {
                    nav.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .select_title(title);
                }
            }
            Next::Stopped { destroy } => {
                notify(machine, session, TitleEvent::Stopped);
                if destroy {
                    notify(machine, session, TitleEvent::Destroyed);
                } else {
                    self.publish_stopped(machine, session);
                }
            }
            Next::Failed(e) => {
                session.log("error", LOG, &format!("title not started: {e}"));
                self.failed = true;
                self.publish_stopped(machine, session);
                notify(machine, session, TitleEvent::Failed);
            }
        }
    }

    fn publish_stopped(&self, machine: &mut Machine, session: &Session) {
        if let Err(e) = publish_title(machine, session, None) {
            session.log("error", LOG, &format!("title context not updated: {e}"));
        }
    }

    fn finish_abandoned(&mut self, machine: &mut Machine, session: &Session) {
        for mut teardown in std::mem::take(&mut self.abandoned) {
            if teardown.poll(machine, session, &BETWEEN_TITLES) == Progress::Quiet {
                teardown.finish(machine, session);
            } else {
                self.abandoned.push(teardown);
            }
        }
    }

    fn report_states(&mut self, machine: &mut Machine, session: &Session) {
        for app in &mut self.apps {
            let Some(state) = app_state(machine, session, app.context) else {
                continue;
            };
            if state == app.last_state {
                continue;
            }
            app.last_state = state;
            let detail = if state == STATE_INVALID {
                format!(": {}", lifecycle::failure_detail(machine, session, app.context))
            } else {
                String::new()
            };
            session.log(
                if state == STATE_INVALID { "error" } else { "info" },
                LOG,
                &format!("{} is {}{detail}", app.name(), lifecycle::state_name(state)),
            );
        }
    }

    /// The HDMV title the disc handed to the host, once per hand-over.
    pub fn take_host_title(&mut self) -> Option<i32> {
        self.host_title.take()
    }

    /// Whether a title could not be started since the last call.
    pub fn take_failure(&mut self) -> bool {
        std::mem::take(&mut self.failed)
    }

    pub fn status(&self, machine: &mut Machine, session: &Session) -> TitleStatus {
        TitleStatus {
            title: self.title,
            switching: !matches!(self.phase, Phase::Idle) || session.title_request_pending(),
            apps: self
                .apps
                .iter()
                .map(|app| AppStatus {
                    xlet_class: app.key.xlet_class.replace('/', "."),
                    oid: app.key.oid,
                    aid: app.key.aid,
                    context: app.context,
                    state: app_state(machine, session, app.context).unwrap_or(-1),
                })
                .collect(),
            abandoned: self.abandoned.len(),
        }
    }

    /// Stop every app for good. Unlike [`TitleManager::poll`] this
    /// waits, for as long as one teardown may take at most.
    pub fn shutdown(&mut self, machine: &mut Machine, session: &Session) {
        while session.next_title_request().is_some() {}
        self.phase = Phase::Idle;
        self.title = None;
        self.stop_apps(machine, session, &[]);
        while !self.apps_stopped(machine, session, &AT_THE_END) {
            // The gate must see this member as blocked, or a collection
            // the dying apps ask for would wait for it.
            machine.publish_thread_roots();
            let gate = machine.stw_gate();
            let _blocked = gate.begin_block();
            std::thread::sleep(SHUTDOWN_POLL);
        }
        self.finish_abandoned(machine, session);
        for teardown in &self.abandoned {
            session.abandon_context(teardown.app.context);
        }
    }
}

fn app_state(machine: &mut Machine, session: &Session, context: JRef) -> Option<i32> {
    machine.local_frame(|machine| {
        let proxy = session.context(context)?.proxy?;
        natutil::fget_i32(machine, proxy, "state").ok()
    })
}
