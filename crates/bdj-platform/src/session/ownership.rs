//! Which app a session registration belongs to, so one app's teardown
//! takes its own registrations and leaves everyone else's.

use std::collections::HashSet;

use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::Machine;

use super::Session;

impl Session {
    /// The app registering `r`: the one whose classloader defined its
    /// class, else the one whose thread is running. Timer threads run
    /// outside every app's group, which is why the class comes first.
    pub(super) fn registering_app(&self, machine: &mut Machine, r: JRef) -> Option<JRef> {
        self.defining_app(machine, r).or_else(|| {
            let group = machine.thread_table().current()?.group();
            self.context_by_group(&group)
        })
    }

    fn defining_app(&self, machine: &mut Machine, r: JRef) -> Option<JRef> {
        let scope = machine.runtime_class(r).ok()?.scope;
        if scope == ScopeId::ROOT {
            return None;
        }
        let s = self.lock();
        s.contexts
            .iter()
            .find(|(_, app)| app.scope == scope)
            .map(|(ctx, _)| *ctx)
    }

    /// The app that registered `r`, while `r` is registered.
    pub fn owner_of(&self, r: JRef) -> Option<JRef> {
        self.lock().roots.get(&r).and_then(|root| root.owner)
    }

    /// The number of objects the session keeps alive.
    pub fn root_count(&self) -> usize {
        self.lock().roots.len()
    }

    /// Remember that `task`'s app scheduled on `timer`. The platform's
    /// own tasks (the shared GUI refresh) belong to nobody, whichever
    /// app's thread first needed them.
    pub(crate) fn track_timer(&self, machine: &mut Machine, timer: JRef, task: JRef) {
        let Some(app) = self.defining_app(machine, task) else {
            return;
        };
        let live = machine.timer_wheel().timer_keys();
        let mut s = self.lock();
        let timers = s.app_timers.entry(app).or_default();
        timers.retain(|t| live.contains(&t.0) && *t != timer);
        timers.push(timer);
    }

    pub(crate) fn take_app_timers(&self, app: JRef) -> Vec<JRef> {
        self.lock().app_timers.remove(&app).unwrap_or_default()
    }

    /// Drop every listener an app registered, anywhere in the session.
    pub(crate) fn purge_app(&self, app: JRef) {
        let owned: HashSet<JRef> = {
            let s = self.lock();
            s.roots
                .iter()
                .filter(|(_, root)| root.owner == Some(app))
                .map(|(r, _)| *r)
                .collect()
        };
        self.purge(|r| r == app || owned.contains(&r));
    }

    pub(crate) fn purge_all_apps(&self) {
        self.purge(|_| true);
    }

    fn purge(&self, gone: impl Fn(JRef) -> bool) {
        self.drop_ue_items(|item| gone(item.context));

        let (pairs, app_state) = {
            let s = self.lock();
            let pairs = |map: &std::collections::HashMap<JRef, Vec<JRef>>| -> Vec<(JRef, JRef)> {
                map.iter()
                    .flat_map(|(owner, list)| list.iter().map(|l| (*owner, *l)))
                    .filter(|(owner, listener)| gone(*owner) || gone(*listener))
                    .collect()
            };
            (pairs(&s.listeners), pairs(&s.app_state_listeners))
        };
        for (owner, listener) in pairs {
            self.remove_listener(owner, listener);
        }
        for (proxy, listener) in app_state {
            self.remove_app_state_listener(proxy, listener);
        }
        for (ctx, listener) in self.status_records() {
            if gone(ctx) || gone(listener) {
                self.remove_status_record(listener);
            }
        }
        let (status, apps_db) = {
            let s = self.lock();
            (s.status_listeners.clone(), s.apps_db_listeners.clone())
        };
        for listener in status.into_iter().filter(|l| gone(*l)) {
            self.remove_status_listener(listener);
        }
        for listener in apps_db.into_iter().filter(|l| gone(*l)) {
            self.remove_apps_db_listener(listener);
        }
    }

    /// Give up on an app whose threads will not end: its callbacks are
    /// dropped and the platform no longer waits for it, but its record
    /// and roots stay for as long as those threads can use them.
    pub(crate) fn abandon_context(&self, app: JRef) {
        self.set_released(app);
        self.lock().load_order.retain(|c| *c != app);
    }

    /// The `DiscTitleContext` every app shares.
    pub fn service_context(&self) -> Option<JRef> {
        self.lock().service_context
    }

    pub(crate) fn set_service_context(&self, machine: &mut Machine, ctx: Option<JRef>) {
        let ctx = ctx.map(|ctx| self.retain(machine, ctx));
        let previous = std::mem::replace(&mut self.lock().service_context, ctx);
        if let Some(previous) = previous {
            self.release(previous);
        }
    }
}
