//! The state all platform natives share: navigator handles, live app contexts, listeners and the
//! log.
//!
//! Never hold the session lock across a Java call. Copy what is needed, drop the lock, then call:
//! the Java code may re-enter a native that takes it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use bdj_vm::mem::{JRef, MemoryCore};
use bdj_vm::Machine;

use crate::navigator::{BdjEvent, Navigator};

mod ownership;

/// What a call into the platform from the host can fail with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BdjError {
    /// The navigator handle was never opened or is already closed.
    InvalidHandle(i64),
    PlatformClosed,
    InvalidEvent(u32),
    /// The Java code called into threw; the text describes the exception.
    Java(String),
}

impl bdj_vm::Carried for BdjError {
    fn refs(&self, _: &mut dyn FnMut(JRef)) {}
}

impl std::fmt::Display for BdjError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BdjError::InvalidHandle(h) => write!(f, "invalid context handle {h}"),
            BdjError::PlatformClosed => write!(f, "platform is closed"),
            BdjError::InvalidEvent(e) => write!(f, "event code {e} is past the sentinel"),
            BdjError::Java(m) => write!(f, "java fault: {m}"),
        }
    }
}

impl std::error::Error for BdjError {}

#[derive(Clone, Debug)]
pub struct LogLine {
    /// `error`, `warn`, `info` or `debug`.
    pub level: String,
    pub name: String,
    pub msg: String,
    /// Seconds since the first line of the session was logged.
    pub t_secs: f64,
}

impl std::fmt::Display for LogLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "[{} +{:.1}s] {}: {}",
            self.level, self.t_secs, self.name, self.msg
        )
    }
}

/// Most lines the log and the media event list keep; the oldest go first.
const RING_BOUND: usize = 1024;

#[derive(Debug)]
pub struct CtxRecord {
    pub oid: u32,
    pub aid: u32,
    /// The name of the app's thread group, which identifies the app a thread belongs to.
    pub group_name: String,
    /// The directory the app's relative paths resolve in.
    pub home: String,
    /// The internal name of the initial class.
    pub xlet_class: String,
    /// The classloader scope the app's classes resolve in; `ROOT` when launched without its own.
    pub scope: bdj_vm::resolve::ScopeId,
    pub args: Vec<String>,
    /// The signature status of the app's JAR; `Unsigned` unless one was verified.
    pub signature: crate::signing::SignatureStatus,
    /// The permissions the app's permission request file asks for; empty without a file.
    pub prf: Vec<String>,
    /// Set on teardown; later callbacks are dropped.
    pub released: bool,
    pub callback_q: JRef,
    pub media_q: JRef,
    pub user_q: JRef,
    /// The AWT queue: painting, focus and input.
    pub awt_q: JRef,
    pub group: JRef,
    /// The `XletRunner`, once it exists.
    pub proxy: Option<JRef>,
    /// The app's `TVTimer`, once it asked for one.
    pub tv_timer: Option<JRef>,
    /// Global handles to demote when the context is released.
    pub globals: Vec<JRef>,
}

impl CtxRecord {
    /// The thread group name of an app: both IDs as eight hex digits.
    pub fn group_name_for(oid: u32, aid: u32) -> String {
        format!("{oid:08x}.{aid:08x}")
    }
}

struct NavSlot {
    nav: Arc<Mutex<dyn Navigator + Send>>,
}

/// How often session tables hold an object. `demotable` is false when the handle was global before
/// the session took it: its other owner releases it.
struct RootRecord {
    count: usize,
    demotable: bool,
    owner: Option<JRef>,
}

#[derive(Default)]
struct Inner {
    navs: HashMap<i64, NavSlot>,
    /// Never 0: that is the null handle.
    next_handle: i64,
    contexts: HashMap<JRef, CtxRecord>,
    /// Contexts by thread group name.
    by_group: HashMap<String, JRef>,
    load_order: Vec<JRef>,
    closed: bool,
    /// The navigator the natives use: the last one opened.
    primary_nav: Option<i64>,
    players: Vec<JRef>,
    title_context: Option<JRef>,
    service_context: Option<JRef>,
    /// The `java.util.Timer`s each app scheduled on. Their threads are outside the app's thread
    /// group, so the group cannot find them.
    app_timers: HashMap<JRef, Vec<JRef>>,
    status: Option<JRef>,
    /// Context and listener pairs.
    status_records: Vec<(JRef, JRef)>,
    /// Listeners by the player or control they registered on.
    listeners: HashMap<JRef, Vec<JRef>>,
    media_events: Vec<MediaRecord>,
    ctx_of_proxy: HashMap<JRef, JRef>,
    apps_db: Option<JRef>,
    apps_db_listeners: Vec<JRef>,
    ue_items: Vec<UeItem>,
    status_listeners: Vec<JRef>,
    /// By proxy object.
    app_state_listeners: HashMap<JRef, Vec<JRef>>,
    event_manager: Option<JRef>,
    /// Every object `Session::retain` keeps alive.
    roots: HashMap<JRef, RootRecord>,
    /// Shares the heap and handle table with every machine, so roots can be released without a
    /// `Machine`.
    memory: Option<MemoryCore>,
}

#[derive(Default)]
pub struct Session {
    inner: Mutex<Inner>,
    log_t0: std::sync::OnceLock<std::time::Instant>,
    log: Mutex<Vec<LogLine>>,
    /// A leaf lock: never take another lock or call Java while holding it.
    gui: Mutex<crate::gui::GuiState>,
    platform_vfs: Mutex<Option<Arc<crate::bluray::vfs::PlatformVfs>>>,
    /// `None` allows everything.
    policy: Mutex<Option<crate::permissions::DiscPolicy>>,
    animations: crate::bluray::ui::Animations,
    exchange: crate::dvb::ixc::Exchange,
    app_table: crate::dvb::attributes::AppTable,
    pub(crate) titles: Mutex<crate::titles::TitleRequests>,
}

impl Session {
    pub fn new() -> Session {
        Session {
            inner: Mutex::new(Inner::default()),
            log_t0: std::sync::OnceLock::new(),
            log: Mutex::new(Vec::new()),
            gui: Mutex::new(crate::gui::GuiState::new()),
            platform_vfs: Mutex::new(None),
            policy: Mutex::new(None),
            animations: Default::default(),
            exchange: Default::default(),
            app_table: Default::default(),
            titles: Mutex::default(),
        }
    }

    /// Sets the file system that overlays local storage on the disc.
    pub fn set_platform_vfs(&self, v: Arc<crate::bluray::vfs::PlatformVfs>) {
        *self.platform_vfs.lock().expect("platform_vfs lock poisoned") = Some(v);
    }

    /// The overlay file system; without one, natives use the machine's own.
    pub fn platform_vfs(&self) -> Option<Arc<crate::bluray::vfs::PlatformVfs>> {
        self.platform_vfs.lock().expect("platform_vfs lock poisoned").clone()
    }

    pub fn set_disc_policy(&self, policy: Option<crate::permissions::DiscPolicy>) {
        *self.policy.lock().expect("policy lock poisoned") = policy;
    }

    /// The policy in force; `None` allows everything.
    pub fn disc_policy(&self) -> Option<crate::permissions::DiscPolicy> {
        self.policy.lock().expect("policy lock poisoned").clone()
    }

    /// The GUI state. A leaf lock: do not call Java while holding it.
    pub fn gui(&self) -> &Mutex<crate::gui::GuiState> {
        &self.gui
    }

    /// The frame-accurate animations.
    pub fn animations(&self) -> &crate::bluray::ui::Animations {
        &self.animations
    }

    /// The application table of the running title.
    pub fn app_table(&self) -> &crate::dvb::attributes::AppTable {
        &self.app_table
    }

    /// The objects applications share through `IxcRegistry`.
    pub fn exchange(&self) -> &crate::dvb::ixc::Exchange {
        &self.exchange
    }

    /// Sets the surface the graphics plane is presented to.
    pub fn set_surface(&self, s: crate::gui::SurfaceSlot) {
        let plane = crate::gui::GuiState::lock(self).plane();
        plane.set_surface(s);
    }

    /// Set the surface the plane behind the video is presented to.
    pub fn set_background_surface(&self, s: crate::gui::SurfaceSlot) {
        let plane = crate::gui::GuiState::lock(self).background();
        plane.set_surface(s);
    }

    /// The surface of the graphics plane, or `None` if nothing shows it.
    pub fn surface(&self) -> Option<crate::gui::SurfaceSlot> {
        let plane = crate::gui::GuiState::lock(self).plane();
        plane.surface()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("session lock poisoned")
    }

    /// Keeps `r` alive while a session table holds it, and returns it. Every table must take its
    /// objects through this: a `JRef` held only in Rust is not a GC root and goes stale.
    ///
    /// The handle is promoted in place because references compare by handle: a second handle would
    /// break Java `==` and split table keys. If promotion fails, this logs it and returns `r`
    /// unrooted.
    pub fn retain(&self, machine: &mut Machine, r: JRef) -> JRef {
        if r.is_null() {
            return r;
        }
        let memory = machine.memory().clone();
        if crate::trace::ROOTS.is_on() {
            let addr = machine.obj_addr(r).map(|a| a.to_string());
            let cls = machine.runtime_type_name(r).unwrap_or_else(|_| "?".into());
            self.log(
                "info",
                "bdj-platform/session",
                &format!("retain-trace: promoting {r:?} (addr {addr:?}, {cls}) in place"),
            );
        }
        // Diagnostic only: keep the object through a second handle instead.
        if crate::trace::RETAIN_TWIN.is_on() {
            let already = {
                let ht = machine.memory().handles();
                ht.is_global(r) || ht.live_global_addrs().contains(&machine.obj_addr(r).unwrap_or(u32::MAX))
            };
            if !already {
                match machine.globalize(r) {
                    Ok(_g) => self.record_retain(r, memory, false, None),
                    Err(e) => self.log(
                        "warn",
                        "bdj-platform/session",
                        &format!("retain: twin globalise of {r:?} failed ({e}) — storing unrooted"),
                    ),
                }
            }
            return r;
        }
        match self.retain_checked(machine, r) {
            Ok(_) => {}
            Err(e) => self.log(
                "warn",
                "bdj-platform/session",
                &format!("retain: promote of {r:?} failed ({e}) — storing unrooted"),
            ),
        }
        r
    }

    /// Like `Session::retain`, but fails instead of returning an unrooted handle.
    pub(crate) fn retain_checked(&self, machine: &mut Machine, r: JRef) -> Result<JRef, bdj_vm::JavaFault> {
        if r.is_null() {
            return Ok(r);
        }
        let memory = machine.memory().clone();
        let already_global = {
            let _heap = machine.memory().heap_lock().lock();
            machine.memory().handles().is_global(r)
        };
        machine.promote_global(r)?;
        let owner = self.registering_app(machine, r);
        self.record_retain(r, memory, !already_global, owner);
        Ok(r)
    }

    fn record_retain(&self, r: JRef, memory: MemoryCore, demotable: bool, owner: Option<JRef>) {
        let mut s = self.lock();
        s.memory.get_or_insert(memory);
        let root = s.roots.entry(r).or_insert(RootRecord {
            count: 0,
            demotable,
            owner,
        });
        root.count += 1;
    }

    /// Undoes one `Session::retain`. The last one lets the object go, unless another owner had
    /// already made the handle global.
    pub fn release(&self, r: JRef) {
        if r.is_null() {
            return;
        }
        let (memory, demotable) = {
            let mut s = self.lock();
            let Some(root) = s.roots.get_mut(&r) else {
                return;
            };
            if root.count > 1 {
                root.count -= 1;
                return;
            }
            let root = s.roots.remove(&r).expect("root record disappeared");
            (s.memory.clone(), root.demotable)
        };
        if demotable {
            if let Some(memory) = memory {
                // Demote through `MemoryCore`: the handle table's lock must be taken under the heap
                // lock.
                let _ = memory.demote_global(r);
            }
        }
    }

    /// Registers a navigator and returns its handle, which is never 0.
    pub fn open(&self, nav: Arc<Mutex<dyn Navigator + Send>>) -> i64 {
        let mut s = self.lock();
        let h = s.next_handle;
        s.next_handle = s.next_handle.wrapping_add(1);
        let h = if h == 0 {
            let h = s.next_handle;
            s.next_handle = s.next_handle.wrapping_add(1);
            h
        } else {
            h
        };
        s.navs.insert(h, NavSlot { nav });
        s.primary_nav = Some(h);
        h
    }

    /// The navigator behind `handle`. Fails if the handle is not open or the platform is closed.
    pub fn navigator(&self, handle: i64) -> Result<Arc<Mutex<dyn Navigator + Send>>, BdjError> {
        let s = self.lock();
        if s.closed {
            return Err(BdjError::PlatformClosed);
        }
        s.navs
            .get(&handle)
            .map(|slot| Arc::clone(&slot.nav))
            .ok_or(BdjError::InvalidHandle(handle))
    }

    /// Closes a handle. Fails if it is not open.
    pub fn close(&self, handle: i64) -> Result<(), BdjError> {
        let mut s = self.lock();
        s.navs
            .remove(&handle)
            .map(|_| ())
            .ok_or(BdjError::InvalidHandle(handle))?;
        if s.primary_nav == Some(handle) {
            s.primary_nav = s.navs.keys().copied().next();
        }
        Ok(())
    }

    /// The handle of the navigator the natives use, if any is open.
    pub fn primary_nav(&self) -> Option<i64> {
        self.lock().primary_nav
    }

    pub fn register_player(&self, machine: &mut Machine, player: JRef) {
        let player = self.retain(machine, player);
        let mut s = self.lock();
        if s.players.contains(&player) {
            drop(s);
            self.release(player);
            return;
        }
        s.players.push(player);
    }

    /// Removes a player; does nothing if it is not registered.
    pub fn unregister_player(&self, player: JRef) {
        let removed = {
            let mut s = self.lock();
            let before = s.players.len();
            s.players.retain(|p| *p != player);
            before != s.players.len()
        };
        if removed {
            self.release(player);
        }
    }

    pub fn players(&self) -> Vec<JRef> {
        self.lock().players.clone()
    }

    pub fn set_title_context(&self, machine: &mut Machine, ctx: Option<JRef>) {
        if let Some(ctx) = ctx {
            let ctx = self.retain(machine, ctx);
            let previous = {
                let mut s = self.lock();
                if s.title_context == Some(ctx) {
                    drop(s);
                    self.release(ctx);
                    return;
                }
                s.title_context.replace(ctx)
            };
            if let Some(old) = previous {
                self.release(old);
            }
        } else {
            let previous = self.lock().title_context.take();
            if let Some(old) = previous {
                self.release(old);
            }
        }
    }

    pub fn title_context(&self) -> Option<JRef> {
        self.lock().title_context
    }

    /// Sets or clears the `org.bluray.bdplus.Status` singleton.
    pub fn set_status(&self, machine: &mut Machine, status: Option<JRef>) {
        if let Some(status) = status {
            let status = self.retain(machine, status);
            let previous = {
                let mut s = self.lock();
                if s.status == Some(status) {
                    drop(s);
                    self.release(status);
                    return;
                }
                s.status.replace(status)
            };
            if let Some(old) = previous {
                self.release(old);
            }
        } else {
            let previous = self.lock().status.take();
            if let Some(old) = previous {
                self.release(old);
            }
        }
    }

    pub fn status(&self) -> Option<JRef> {
        self.lock().status
    }

    /// Adds a `Status` listener and the context it is called in; a repeated pair is ignored.
    pub fn add_status_record(&self, machine: &mut Machine, ctx: JRef, listener: JRef) {
        let ctx = self.retain(machine, ctx);
        let listener = self.retain(machine, listener);
        let mut s = self.lock();
        if s.status_records.contains(&(ctx, listener)) {
            drop(s);
            self.release(ctx);
            self.release(listener);
            return;
        }
        s.status_records.push((ctx, listener));
    }

    pub fn remove_status_record(&self, listener: JRef) {
        let removed = {
            let mut s = self.lock();
            let mut removed = Vec::new();
            s.status_records.retain(|pair| {
                if pair.1 == listener {
                    removed.push(*pair);
                    false
                } else {
                    true
                }
            });
            removed
        };
        for (ctx, listener) in removed {
            self.release(ctx);
            self.release(listener);
        }
    }

    /// The `Status` listeners as context and listener pairs.
    pub fn status_records(&self) -> Vec<(JRef, JRef)> {
        self.lock().status_records.clone()
    }

    /// Adds a listener to a player or control. Null and repeated listeners are ignored: discs do
    /// register null ones.
    pub fn add_listener(&self, machine: &mut Machine, owner: JRef, listener: JRef) {
        if listener.is_null() {
            self.log(
                "info",
                "bdj-platform/session",
                &format!("add_listener: null listener dropped (owner {owner:?})"),
            );
            return;
        }
        let owner = self.retain(machine, owner);
        let listener = self.retain(machine, listener);
        if crate::trace::ROOTS.is_on() {
            let ocls = machine.runtime_type_name(owner).unwrap_or_else(|_| "?".into());
            let lcls = machine.runtime_type_name(listener).unwrap_or_else(|_| "?".into());
            self.log(
                "info",
                "bdj-platform/session",
                &format!(
                    "add_listener-trace: owner {owner:?} ({ocls}) <- listener {listener:?} ({lcls})"
                ),
            );
        }
        let mut s = self.lock();
        let list = s.listeners.entry(owner).or_default();
        if list.contains(&listener) {
            drop(s);
            self.release(owner);
            self.release(listener);
            return;
        }
        list.push(listener);
    }

    pub fn remove_listener(&self, owner: JRef, listener: JRef) {
        let removed = {
            let mut s = self.lock();
            let mut removed = 0;
            if let Some(list) = s.listeners.get_mut(&owner) {
                let before = list.len();
                list.retain(|l| *l != listener);
                removed = before - list.len();
            }
            if s.listeners.get(&owner).is_some_and(Vec::is_empty) {
                s.listeners.remove(&owner);
            }
            removed
        };
        for _ in 0..removed {
            self.release(owner);
            self.release(listener);
        }
    }

    /// An owner's listeners (empty when none).
    pub fn listeners(&self, machine: &Machine, owner: JRef) -> Vec<JRef> {
        Self::kept(machine, self.lock().listeners.get(&owner).cloned().unwrap_or_default())
    }

    pub fn live_handles(&self) -> usize {
        self.lock().navs.len()
    }

    pub fn closed(&self) -> bool {
        self.lock().closed
    }

    /// Marks the platform shut down, after which every navigator lookup fails.
    pub fn set_closed(&self, closed: bool) {
        self.lock().closed = closed;
    }

    pub fn insert_context(&self, machine: &mut Machine, ctx: JRef, record: CtxRecord) {
        let ctx = self.retain(machine, ctx);
        let mut s = self.lock();
        s.by_group.insert(record.group_name.clone(), ctx);
        s.load_order.push(ctx);
        s.contexts.insert(ctx, record);
    }

    /// A copy of a context's record.
    pub fn context(&self, ctx: JRef) -> Option<CtxRecord> {
        self.lock().contexts.get(&ctx).map(|r| CtxRecord {
            oid: r.oid,
            aid: r.aid,
            group_name: r.group_name.clone(),
            home: r.home.clone(),
            xlet_class: r.xlet_class.clone(),
            args: r.args.clone(),
            scope: r.scope,
            signature: r.signature,
            prf: r.prf.clone(),
            released: r.released,
            callback_q: r.callback_q,
            media_q: r.media_q,
            user_q: r.user_q,
            awt_q: r.awt_q,
            group: r.group,
            proxy: r.proxy,
            tv_timer: r.tv_timer,
            globals: r.globals.clone(),
        })
    }

    pub fn context_by_group(&self, group: &str) -> Option<JRef> {
        self.lock().by_group.get(group).copied()
    }

    /// The app started in a classloader scope of its own.
    pub fn context_by_scope(&self, scope: bdj_vm::resolve::ScopeId) -> Option<JRef> {
        self.lock().contexts.iter().find(|(_, r)| r.scope == scope).map(|(ctx, _)| *ctx)
    }

    /// The classloader scope of the app that owns a thread group; `None` outside any app.
    pub fn scope_by_group(&self, group: &str) -> Option<bdj_vm::resolve::ScopeId> {
        let s = self.lock();
        let ctx = s.by_group.get(group).copied()?;
        s.contexts.get(&ctx).map(|r| r.scope)
    }

    /// Makes a context drop later callbacks.
    pub fn set_released(&self, ctx: JRef) {
        if let Some(r) = self.lock().contexts.get_mut(&ctx) {
            r.released = true;
        }
    }

    /// Sets the context's proxy. The caller must already have made the handle global; releasing the
    /// context demotes it.
    pub fn set_proxy(&self, ctx: JRef, proxy: JRef) {
        let mut s = self.lock();
        if let Some(r) = s.contexts.get_mut(&ctx) {
            r.proxy = Some(proxy);
            r.globals.push(proxy);
        }
        s.ctx_of_proxy.insert(proxy, ctx);
    }

    pub fn set_signature(&self, ctx: JRef, status: crate::signing::SignatureStatus) {
        let mut s = self.lock();
        if let Some(r) = s.contexts.get_mut(&ctx) {
            r.signature = status;
        }
    }

    pub fn set_prf(&self, ctx: JRef, prf: Vec<String>) {
        let mut s = self.lock();
        if let Some(r) = s.contexts.get_mut(&ctx) {
            r.prf = prf;
        }
    }

    /// Hands a global handle to the context, to demote when it is released.
    pub fn add_global(&self, ctx: JRef, r: JRef) {
        if let Some(rec) = self.lock().contexts.get_mut(&ctx) {
            rec.globals.push(r);
        }
    }

    /// Set the record's TVTimer.
    pub fn set_tv_timer(&self, machine: &mut Machine, ctx: JRef, tv: Option<JRef>) {
        let tv = tv.map(|t| self.retain(machine, t));
        let old = match self.lock().contexts.get_mut(&ctx) {
            Some(r) => std::mem::replace(&mut r.tv_timer, tv),
            None => tv,
        };
        old.into_iter().for_each(|t| self.release(t));
    }

    pub fn set_args(&self, ctx: JRef, args: Vec<String>) {
        if let Some(r) = self.lock().contexts.get_mut(&ctx) {
            r.args = args;
        }
    }

    /// Removes a context and its registrations. The caller must demote the global handles left in
    /// the returned record.
    pub fn remove_context(&self, ctx: JRef) -> Option<CtxRecord> {
        let mut releases = Vec::new();
        let mut record = {
            let mut s = self.lock();
            let r = s.contexts.remove(&ctx)?;
            s.by_group.remove(&r.group_name);
            s.app_timers.remove(&ctx);
            s.load_order.retain(|c| *c != ctx);
            releases.push(ctx);

            // Either side of a pair may be the context, and adding the pair retained both sides.
            let records = std::mem::take(&mut s.status_records);
            for (owner, listener) in records {
                if owner == ctx || listener == ctx {
                    releases.push(owner);
                    releases.push(listener);
                } else {
                    s.status_records.push((owner, listener));
                }
            }

            // The context may be the owner or a listener here; each pair retained both.
            if let Some(list) = s.listeners.remove(&ctx) {
                for listener in list {
                    releases.push(ctx);
                    releases.push(listener);
                }
            }
            let owners: Vec<JRef> = s.listeners.keys().copied().collect();
            for owner in owners {
                let mut remove_owner = false;
                if let Some(list) = s.listeners.get_mut(&owner) {
                    list.retain(|listener| {
                        if *listener == ctx {
                            releases.push(owner);
                            releases.push(ctx);
                            false
                        } else {
                            true
                        }
                    });
                    remove_owner = list.is_empty();
                }
                if remove_owner {
                    s.listeners.remove(&owner);
                }
            }

            // These lists retain only the listener.
            if let Some(list) = s.app_state_listeners.remove(&ctx) {
                releases.extend(list);
            }
            let proxies: Vec<JRef> = s.app_state_listeners.keys().copied().collect();
            for proxy in proxies {
                let mut remove_proxy = false;
                if let Some(list) = s.app_state_listeners.get_mut(&proxy) {
                    list.retain(|listener| {
                        if *listener == ctx {
                            releases.push(ctx);
                            false
                        } else {
                            true
                        }
                    });
                    remove_proxy = list.is_empty();
                }
                if remove_proxy {
                    s.app_state_listeners.remove(&proxy);
                }
            }
            if let Some(proxy) = r.proxy {
                if let Some(list) = s.app_state_listeners.remove(&proxy) {
                    releases.extend(list);
                }
                if s.ctx_of_proxy.get(&proxy) == Some(&ctx) {
                    s.ctx_of_proxy.remove(&proxy);
                }
            }
            Some(r)
        };
        for root in releases {
            self.release(root);
        }
        if let Some(record) = record.as_mut() {
            // A session table may still hold one of these objects. Its last release then demotes
            // the handle; only the rest are left to the caller.
            let mut context_owned = Vec::new();
            {
                let mut s = self.lock();
                for root in record.globals.drain(..) {
                    if let Some(root_record) = s.roots.get_mut(&root) {
                        root_record.demotable = true;
                    } else {
                        context_owned.push(root);
                    }
                }
            }
            record.globals = context_owned;
        }
        record
    }

    pub fn load_order(&self) -> Vec<JRef> {
        self.lock().load_order.clone()
    }

    /// Adds a log line, dropping the oldest when full.
    pub fn log(&self, level: &str, name: &str, msg: &str) {
        let t0 = *self.log_t0.get_or_init(std::time::Instant::now);
        let t_secs = t0.elapsed().as_secs_f64();
        let mut l = self.log.lock().expect("log lock poisoned");
        l.push(LogLine {
            level: level.to_string(),
            name: name.to_string(),
            msg: msg.to_string(),
            t_secs,
        });
        if l.len() > RING_BOUND {
            let drop_n = l.len() - RING_BOUND;
            l.drain(..drop_n);
        }
    }

    pub fn drain_log(&self) -> Vec<LogLine> {
        let mut l = self.log.lock().expect("log lock poisoned");
        l.drain(..).collect()
    }


    /// Notes a media event that was routed, dropping the oldest when full.
    pub fn record_media_event(&self, event: BdjEvent, param: i32) {
        let mut s = self.lock();
        s.media_events.push(MediaRecord { event, param });
        if s.media_events.len() > RING_BOUND {
            let drop_n = s.media_events.len() - RING_BOUND;
            s.media_events.drain(..drop_n);
        }
    }

    pub fn drain_media_events(&self) -> Vec<MediaRecord> {
        let mut s = self.lock();
        std::mem::take(&mut s.media_events)
    }

    pub fn ctx_of_proxy(&self, proxy: JRef) -> Option<JRef> {
        self.lock().ctx_of_proxy.get(&proxy).copied()
    }

    pub fn apps_db(&self) -> Option<JRef> {
        self.lock().apps_db
    }

    pub fn set_apps_db(&self, machine: &mut Machine, obj: JRef) {
        let obj = self.retain(machine, obj);
        self.lock().apps_db = Some(obj);
    }

    /// The registered `AppsDatabaseEventListener`s.
    pub fn apps_db_listeners(&self, machine: &Machine) -> Vec<JRef> {
        Self::kept(machine, self.lock().apps_db_listeners.clone())
    }

    /// Adds an `AppsDatabaseEventListener`; a repeated one is ignored.
    pub fn add_apps_db_listener(&self, machine: &mut Machine, listener: JRef) {
        let listener = self.retain(machine, listener);
        let mut s = self.lock();
        if s.apps_db_listeners.contains(&listener) {
            drop(s);
            self.release(listener);
            return;
        }
        s.apps_db_listeners.push(listener);
    }

    pub fn remove_apps_db_listener(&self, listener: JRef) {
        let removed = {
            let mut s = self.lock();
            let before = s.apps_db_listeners.len();
            s.apps_db_listeners.retain(|l| *l != listener);
            before != s.apps_db_listeners.len()
        };
        if removed {
            self.release(listener);
        }
    }

    pub fn event_manager(&self) -> Option<JRef> {
        self.lock().event_manager
    }

    pub fn set_event_manager(&self, machine: &mut Machine, obj: JRef) {
        let obj = self.retain(machine, obj);
        self.lock().event_manager = Some(obj);
    }

    /// The user-event registrations, kept for the running native: a listener may
    /// unregister any of them.
    pub fn ue_items(&self, machine: &Machine) -> Vec<UeItem> {
        let items = self.lock().ue_items.clone();
        items.iter().flat_map(UeItem::refs).for_each(|r| _ = machine.keep_local(r));
        items
    }

    /// Replace the user-event registrations.
    pub fn set_ue_items(&self, machine: &mut Machine, items: Vec<UeItem>) {
        items.iter().flat_map(UeItem::refs).for_each(|r| _ = self.retain(machine, r));
        let old = std::mem::replace(&mut self.lock().ue_items, items);
        old.iter().flat_map(UeItem::refs).for_each(|r| self.release(r));
    }

    /// Drop the user-event registrations `gone` says so of.
    pub fn drop_ue_items(&self, gone: impl Fn(&UeItem) -> bool) {
        let dropped: Vec<UeItem> = self.lock().ue_items.extract_if(.., |item| gone(item)).collect();
        dropped.iter().flat_map(UeItem::refs).for_each(|r| self.release(r));
    }

    /// `listeners`, kept for the running native: one may unregister another.
    fn kept(machine: &Machine, listeners: Vec<JRef>) -> Vec<JRef> {
        listeners.into_iter().map(|l| machine.keep_local(l)).collect()
    }

    /// The registered `ResourceStatusListener`s.
    pub fn status_listeners(&self, machine: &Machine) -> Vec<JRef> {
        Self::kept(machine, self.lock().status_listeners.clone())
    }

    /// Adds a `ResourceStatusListener`; a repeated one is ignored.
    pub fn add_status_listener(&self, machine: &mut Machine, listener: JRef) {
        let listener = self.retain(machine, listener);
        let mut s = self.lock();
        if s.status_listeners.contains(&listener) {
            drop(s);
            self.release(listener);
            return;
        }
        s.status_listeners.push(listener);
    }

    pub fn remove_status_listener(&self, listener: JRef) {
        let removed = {
            let mut s = self.lock();
            let before = s.status_listeners.len();
            s.status_listeners.retain(|l| *l != listener);
            before != s.status_listeners.len()
        };
        if removed {
            self.release(listener);
        }
    }

    /// The `AppStateChangeEventListener`s registered on a proxy.
    pub fn app_state_listeners(&self, machine: &Machine, proxy: JRef) -> Vec<JRef> {
        Self::kept(machine, self.lock().app_state_listeners.get(&proxy).cloned().unwrap_or_default())
    }

    /// Adds an `AppStateChangeEventListener` to a proxy; a repeated one is ignored.
    pub fn add_app_state_listener(&self, machine: &mut Machine, proxy: JRef, listener: JRef) {
        let listener = self.retain(machine, listener);
        let mut s = self.lock();
        let list = s.app_state_listeners.entry(proxy).or_default();
        if list.contains(&listener) {
            drop(s);
            self.release(listener);
            return;
        }
        list.push(listener);
    }

    pub fn remove_app_state_listener(&self, proxy: JRef, listener: JRef) {
        let removed = {
            let mut s = self.lock();
            let mut removed = false;
            if let Some(list) = s.app_state_listeners.get_mut(&proxy) {
                let before = list.len();
                list.retain(|l| *l != listener);
                removed = before != list.len();
            }
            removed
        };
        if removed {
            self.release(listener);
        }
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MediaRecord {
    pub event: BdjEvent,
    /// Its parameter; the meaning depends on the event.
    pub param: i32,
}

/// A user event as family, type and code.
pub type UeKey = (i32, i32, i32);

#[derive(Clone, Debug)]
pub struct UeItem {
    /// The app that registered.
    pub context: JRef,
    /// The listener; `None` for exclusive access to AWT events.
    pub listener: Option<JRef>,
    /// Who to ask to give up exclusive access; `None` for shared access.
    pub client: Option<JRef>,
    pub repo: JRef,
    /// Whether other apps are kept from these events.
    pub exclusive: bool,
    /// The repository's keys at registration; later changes to it have no effect.
    pub events: Vec<UeKey>,
}

impl UeItem {
    /// The objects a registration keeps alive.
    pub fn refs(&self) -> impl Iterator<Item = JRef> {
        [self.listener, self.client, Some(self.repo)].into_iter().flatten()
    }
    /// Whether the registration covers `key`.
    pub fn contains(&self, key: UeKey) -> bool {
        self.events.contains(&key)
    }

    /// Whether this is exclusive access to AWT events, which go to the focused component and not to
    /// a queue.
    pub fn awt_exclusive(&self) -> bool {
        self.exclusive && self.listener.is_none()
    }

    pub fn ue_exclusive(&self) -> bool {
        self.exclusive && self.listener.is_some()
    }
}