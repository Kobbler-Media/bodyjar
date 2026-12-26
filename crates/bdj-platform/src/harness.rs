//! A complete platform to run applications in: machine, classes, session and planes, with calls to
//! drive applications, send events and wait with a time limit.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bdj_vm::mem::JRef;
use bdj_vm::{Machine, MapClassLoader, Value};

use crate::app::context::{enqueue, Queue};
use crate::lifecycle::{self, AppSpec};
use crate::navigator::{BdjEvent, Navigator};
use crate::session::{BdjError, LogLine, Session};

/// A machine with all platform classes, attached to the thread that made it.
pub struct Harness {
    pub machine: Machine,
    pub session: Arc<Session>,
    pub plane: bdj_graphics::PlaneReadout,
    /// Reads the plane behind the video, closed until an application sets a background colour or
    /// image. A player shows it wherever neither video nor graphics cover it.
    pub background: bdj_graphics::PlaneReadout,
    /// The files Java sees: the disc below, a writable overlay above.
    platform_vfs: Arc<crate::bluray::vfs::PlatformVfs>,
    captured: Arc<Mutex<Vec<String>>>,
}

/// The number of output writes kept; reaching it drops the older half.
const CAPTURE_BOUND: usize = 16 * 1024;

impl Harness {
    /// A platform with extra classes, given as internal name and classfile, and SDR planes.
    pub fn new(extra_classes: Vec<(&'static str, Vec<u8>)>) -> Harness {
        let session = Arc::new(Session::new());
        let plane_handles = bdj_graphics::PlaneCompositor::build();
        session.set_surface(plane_handles.slot);
        let background = bdj_graphics::PlaneCompositor::build();
        session.set_background_surface(background.slot);
        let mut loader = MapClassLoader::new();
        for (name, bytes) in bdj_corelib::classes() {
            loader.insert(name, bytes);
        }
        for (name, bytes) in lifecycle::platform_classes() {
            loader.insert(name, bytes);
        }
        for (name, bytes) in extra_classes {
            loader.insert(name, bytes);
        }
        let mut machine = Machine::new(Box::new(loader));
        bdj_corelib::install(&mut machine);
        lifecycle::register_natives(&mut machine, Arc::clone(&session));
        machine.attach_current_thread("main");
        let captured: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let sink: bdj_vm::vfs::OutputSink = {
            let captured = Arc::clone(&captured);
            Arc::new(move |text: &str| {
                let mut lines = captured.lock().unwrap();
                if lines.len() == CAPTURE_BOUND {
                    lines.drain(..CAPTURE_BOUND / 2);
                }
                lines.push(text.to_string());
            })
        };
        machine.set_output_sink(Arc::new(sink));
        let disc = Arc::new(bdj_vm::MemoryVfs::new());
        let platform_vfs = Arc::new(crate::bluray::vfs::PlatformVfs::new(disc.clone()));
        machine.set_vfs(Arc::clone(&platform_vfs) as Arc<dyn bdj_vm::Vfs>);
        session.set_platform_vfs(Arc::clone(&platform_vfs));
        Harness {
            machine,
            session,
            plane: plane_handles.readout,
            background: background.readout,
            platform_vfs,
            captured,
        }
    }

    /// The files Java sees; `disc()` and `overlay()` give its layers.
    pub fn platform_vfs(&self) -> &Arc<crate::bluray::vfs::PlatformVfs> {
        &self.platform_vfs
    }

    pub fn set_platform_vfs(&mut self, platform_vfs: Arc<crate::bluray::vfs::PlatformVfs>) {
        self.machine
            .set_vfs(platform_vfs.clone() as Arc<dyn bdj_vm::Vfs>);
        self.session.set_platform_vfs(platform_vfs.clone());
        self.platform_vfs = platform_vfs;
    }

    pub fn install_policy(&self, policy: crate::permissions::DiscPolicy) {
        self.session.set_disc_policy(Some(policy));
    }

    /// Goes back to allowing everything.
    pub fn clear_policy(&self) {
        self.session.set_disc_policy(None);
    }

    /// Loads an application and installs the policy that follows from its signature, its permission
    /// requests and the player profile in `psr31`. Fails on a malformed jar signature.
    pub fn load_app_derived(
        &mut self,
        spec: &AppSpec,
        jar_bytes: &[u8],
        trust: &crate::signing::TrustList,
        psr31: i32,
    ) -> Result<JRef, BdjError> {
        let status = crate::signing::verify_jar(jar_bytes, trust)
            .map_err(|e| BdjError::Java(format!("jar signature: {e}")))?;
        let ctx =
            lifecycle::load(&mut self.machine, &self.session, spec)
                .map_err(|e| BdjError::Java(format!("load: {e}")))?;
        self.session.set_signature(ctx, status);
        let group = crate::session::CtxRecord::group_name_for(spec.oid, spec.aid);
        self.session.log(
            "info",
            crate::signing::SIGNING_LOGGER,
            &format!("signature status: {status} ({group} {})", spec.xlet_class),
        );
        let rec: crate::session::CtxRecord =
            self.session.context(ctx).ok_or_else(|| {
                BdjError::Java("load_app_derived: no context record".into())
            })?;
        let family = crate::policy::profile_family_from_psr31(psr31);
        let policy = crate::permissions::DiscPolicy::derive(family, status, &rec.prf);
        let line = format!(
            "policy derived: family {}, status {status}, prf {}, gated {}, \
             network {}, /LOCAL {}, /PERSISTENT {} ({group} {})",
            policy.profile_family,
            policy.requested.len(),
            policy.gated.len(),
            if policy.network_available { "yes" } else { "no" },
            if policy.local_store { "yes" } else { "no" },
            if policy.persistent_store { "yes" } else { "no" },
            spec.xlet_class,
        );
        self.session
            .log("info", crate::permissions::PERMISSION_LOGGER, &line);
        self.session.set_disc_policy(Some(policy));
        Ok(ctx)
    }

    /// Connects a navigator; the result is the handle that events need.
    pub fn open(
        &self,
        nav: Arc<Mutex<dyn Navigator + Send>>,
    ) -> i64 {
        self.session.open(nav)
    }

    /// Loads an application and returns its context; panics when that fails.
    pub fn load_app(&mut self, spec: &AppSpec) -> JRef {
        lifecycle::load(&mut self.machine, &self.session, spec)
            .unwrap_or_else(|e| panic!("load_app: {e}"))
    }

    /// Loads an application and records the signature status of its jar, also when it is unsigned.
    /// Fails on malformed signature files.
    pub fn load_app_signed(
        &mut self,
        spec: &AppSpec,
        jar_bytes: &[u8],
        trust: &crate::signing::TrustList,
    ) -> Result<JRef, BdjError> {
        let status = crate::signing::verify_jar(jar_bytes, trust)
            .map_err(|e| BdjError::Java(format!("jar signature: {e}")))?;
        let ctx =
            lifecycle::load(&mut self.machine, &self.session, spec)
                .map_err(|e| BdjError::Java(format!("load: {e}")))?;
        self.session.set_signature(ctx, status);
        let group = crate::session::CtxRecord::group_name_for(spec.oid, spec.aid);
        self.session.log(
            "info",
            crate::signing::SIGNING_LOGGER,
            &format!("signature status: {status} ({group} {})", spec.xlet_class),
        );
        Ok(ctx)
    }

    /// Loads the Xlet and calls `initXlet`; it ends up paused.
    pub fn init_app(&mut self, ctx: JRef) {
        lifecycle::init(&mut self.machine, &self.session, ctx)
            .unwrap_or_else(|e| panic!("init_app: {e}"))
    }

    pub fn start_app(&mut self, ctx: JRef) {
        lifecycle::start(&mut self.machine, &self.session, ctx)
            .unwrap_or_else(|e| panic!("start_app: {e}"))
    }

    pub fn start_app_with_args(&mut self, ctx: JRef, args: &[&str]) {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        lifecycle::start_with_args(&mut self.machine, &self.session, ctx, &owned)
            .unwrap_or_else(|e| panic!("start_app_with_args: {e}"))
    }

    pub fn pause_app(&mut self, ctx: JRef) {
        lifecycle::pause(&mut self.machine, &self.session, ctx)
            .unwrap_or_else(|e| panic!("pause_app: {e}"))
    }

    /// Calls `startXlet` on a paused Xlet.
    pub fn resume_app(&mut self, ctx: JRef) {
        lifecycle::resume(&mut self.machine, &self.session, ctx)
            .unwrap_or_else(|e| panic!("resume_app: {e}"))
    }

    pub fn notify_destroyed(&mut self, ctx: JRef) {
        lifecycle::notify_destroyed(&mut self.machine, &self.session, ctx)
            .unwrap_or_else(|e| panic!("notify_destroyed: {e}"))
    }

    /// Stops an application and frees its context.
    pub fn release_app(&mut self, ctx: JRef) {
        lifecycle::release(&mut self.machine, &self.session, ctx)
            .unwrap_or_else(|e| panic!("release_app: {e}"))
    }

    /// The state of the application's proxy; see [`lifecycle::state_name`].
    pub fn proxy_state(&mut self, ctx: JRef) -> i32 {
        let session = &self.session;
        self.machine.local_frame(|m| lifecycle::proxy_state(m, session, ctx).unwrap_or_else(|e| panic!("proxy_state: {e}")))
    }

    /// Waits for a proxy state; false when the time runs out.
    pub fn wait_state(&mut self, ctx: JRef, target: i32, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            // Must not count as blocked: it runs Java, which the collector has to stop.
            if self.proxy_state(ctx) == target {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }

            // The collector waits for every member, so count as blocked while asleep, with roots
            // published.
            self.machine.publish_thread_roots();
            let gate = self.machine.stw_gate();
            {
                let _blocked = gate.begin_block();
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// Calls a static factory that returns a `Callback`. `arg_desc` is the descriptor of its
    /// parameters without the parentheses.
    pub fn make_callback(&mut self, class: &str, factory: &str, arg_desc: &str, args: &[Value]) -> JRef {
        let desc = format!("({arg_desc})Lorg/bodyjar/Callback;");
        let r = self
            .machine
            .invoke_static(class, factory, &desc, args)
            .unwrap_or_else(|e| panic!("make_callback {class}.{factory}: {e}"));
        match r {
            Some(Value::Ref(j)) => j,
            other => panic!("make_callback {class}.{factory}: returned {other:?}"),
        }
    }

    /// Queues a callback; false when the application has ended.
    pub fn enqueue(&mut self, ctx: JRef, queue: Queue, callback: JRef) -> bool {
        enqueue(&mut self.machine, &self.session, ctx, queue, callback)
            .unwrap_or_else(|e| panic!("enqueue: {e}"))
    }

    /// An Xlet property as text; `None` when it is not a string.
    pub fn get_xlet_property(&mut self, ctx: JRef, key: &str) -> Option<String> {
        let k = self.machine.new_string_obj(key).ok()?;
        match self.machine.call_method(
            ctx,
            "getXletProperty",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[Value::Ref(k)],
        ) {
            Ok(Value::Ref(r)) if !r.is_null() => {
                let units = self.machine.str_units_of(r).ok()?;
                Some(bdj_vm::objects::str_from_utf16(&units))
            }
            _ => None,
        }
    }

    pub fn get_xlet_args(&mut self, ctx: JRef) -> Vec<String> {
        let k = self.machine.new_string_obj("javax.tv.xlet.args").unwrap();
        match self.machine.call_method(
            ctx,
            "getXletProperty",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[Value::Ref(k)],
        ) {
            Ok(Value::Ref(r)) if !r.is_null() => {
                let len = self.machine.arr_len_of(r).unwrap_or(0) as usize;
                (0..len)
                    .filter_map(|i| {
                        let slot = self.machine.ref_slot(r, i as u32).ok()?;
                        let units = self.machine.str_units_of(slot).ok()?;
                        Some(bdj_vm::objects::str_from_utf16(&units))
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Sends a player event; `pending` lists the applications a start event loads.
    pub fn process_event(
        &mut self,
        handle: i64,
        ev: BdjEvent,
        param: i32,
        pending: &[AppSpec],
    ) -> Result<bool, BdjError> {
        lifecycle::process_event(
            &mut self.machine,
            &self.session,
            handle,
            ev.wire(),
            param,
            pending,
        )
    }

    /// Sends a remote control key as `bd_user_input` does: one without flags is pressed, typed and
    /// released.
    pub fn user_input(
        &mut self,
        handle: i64,
        key: u32,
        pending: &[AppSpec],
    ) -> Result<bool, BdjError> {
        crate::dispatch::user_input(
            &mut self.machine,
            &self.session,
            handle,
            key,
            pending,
        )
    }

    pub fn shutdown(&mut self) -> Result<(), BdjError> {
        lifecycle::shutdown(&mut self.machine, &self.session)
    }

    /// Presses, types and releases a key given as its AWT code.
    pub fn inject_key(&mut self, code: i32) -> bool {
        crate::dvb::event::inject_key(&mut self.machine, &self.session, code)
    }

    /// Presents pending drawing.
    pub fn gui_sync(&self) {
        crate::gui::sync(&self.session);
    }

    pub fn drain_log(&self) -> Vec<LogLine> {
        self.session.drain_log()
    }

    /// What was written to `System.out` and `System.err`, and the log.
    pub fn captured(&self) -> String {
        self.captured.lock().unwrap().concat()
    }

    /// The captured output since the last call.
    pub fn take_captured(&self) -> String {
        std::mem::take(&mut *self.captured.lock().unwrap()).concat()
    }

    pub fn clear_captured(&self) {
        self.captured.lock().unwrap().clear();
    }

    pub fn live_threads_in(&self, group: &str) -> usize {
        self.machine
            .thread_table()
            .live_records()
            .iter()
            .filter(|r| !r.is_terminated() && r.group() == group)
            .count()
    }
}

impl Harness {
    /// Polls until `cond` holds, letting the collector run meanwhile; false when the time runs out.
    pub fn wait_for(&mut self, cond: impl Fn(&Harness) -> bool, watchdog: Duration) -> bool {
        let gate = self.machine.stw_gate();
        self.machine.publish_thread_roots();
        let _blocked = gate.begin_block();
        wait_until(|| cond(self), watchdog)
    }
}

/// Polls until `cond` holds; false when the time runs out. A thread of a machine needs
/// [`Harness::wait_for`], or it holds up the collector.
pub fn wait_until(mut cond: impl FnMut() -> bool, watchdog: Duration) -> bool {
    let deadline = Instant::now() + watchdog;
    loop {
        if cond() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::CtxRecord;
    use crate::signing::SignatureStatus;
    use bdj_corelib::emitter::{ClassBuilder, ACCESS_PUBLIC};
    use bdj_vm::resolve::ScopeId;
    use std::sync::mpsc;
    use std::thread;

    /// The new proxy's zeroed state is STARTED, so waiting for PAUSED takes the full time.
    fn proxy_only_world() -> (Harness, JRef) {
        proxy_world("org/bodyjar/XletRunner", vec![])
    }

    fn proxy_world(
        class_name: &'static str,
        extra_classes: Vec<(&'static str, Vec<u8>)>,
    ) -> (Harness, JRef) {
        let mut h = Harness::new(extra_classes);
        let entry = h
            .machine
            .load_class(class_name)
            .expect("load proxy class");
        let layout = h.machine.instance_layout(&entry).expect("proxy layout");
        let proxy = h
            .machine
            .alloc_instance_obj(&entry, &layout)
            .expect("allocate proxy without starting its thread");
        h.session.insert_context(
            &mut h.machine,
            proxy,
            CtxRecord {
                oid: 0,
                aid: 0,
                group_name: "stw-wait".to_string(),
                home: String::new(),
                xlet_class: String::new(),
                args: Vec::new(),
                scope: ScopeId::ROOT,
                signature: SignatureStatus::Unsigned,
                prf: Vec::new(),
                released: false,
                callback_q: JRef::NULL,
                media_q: JRef::NULL,
                user_q: JRef::NULL,
                awt_q: JRef::NULL,
                group: JRef::NULL,
                proxy: Some(proxy),
                tv_timer: None,
                globals: vec![proxy],
            },
        );
        (h, proxy)
    }

    #[test]
    fn wait_state_does_not_hold_stw_block_across_java_calls() {
        const PROBE: &str = "basics/WaitStateProbeProxy";
        let mut builder = ClassBuilder::new();
        builder.method(
            ACCESS_PUBLIC | bdj_corelib::emitter::ACCESS_NATIVE,
            "getState",
            "()I",
        );
        let bytes = builder.build(PROBE, Some("org/bodyjar/XletRunner"), ACCESS_PUBLIC);
        let (mut h, ctx) = proxy_world(PROBE, vec![(PROBE, bytes)]);

        let observed = Arc::new(Mutex::new(Vec::new()));
        let native_observed = Arc::clone(&observed);
        h.machine.register_native(PROBE, "getState", "()I", move |_, ctx| {
            let blocked = ctx.machine().stw_gate().blocked_count();
            native_observed.lock().unwrap().push(blocked);
            Ok(Some(Value::Int(3)))
        });

        assert!(
            h.wait_state(ctx, 3, Duration::from_millis(100)),
            "the probe's target state must be observed"
        );
        let observed = observed.lock().unwrap();
        assert_eq!(observed.len(), 1, "the native probe must run exactly once");
        assert_eq!(
            observed[0], 0,
            "wait_state held an STW blocked guard while executing Java getState"
        );
    }

    #[test]
    fn wait_state_registers_host_wait_with_stw_gate() {
        let (mut h, ctx) = proxy_only_world();
        // The observer never parks for a collection.
        h.machine.set_collect_always(false);
        let gate = h.machine.stw_gate();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();
        let observer_gate = Arc::clone(&gate);
        let observer = thread::spawn(move || {
            // This thread plays the collector: it joins, but must not count as the one that is
            // parked.
            observer_gate.join_session();
            ready_tx.send(()).expect("observer ready");
            loop {
                if observer_gate.parked_count() + observer_gate.blocked_count()
                    >= observer_gate.present_count().saturating_sub(1)
                {
                    result_tx.send(true).expect("round result");
                    break;
                }
                if done_rx.try_recv().is_ok() {
                    result_tx.send(false).expect("round result");
                    break;
                }
                thread::sleep(Duration::from_millis(1));
            }
            observer_gate.leave_session();
        });

        ready_rx.recv().expect("observer joined the session");
        assert_eq!(gate.present_count(), 2, "main + initiator members");
        let reached = h.wait_state(ctx, 3, Duration::from_millis(500));
        let _ = done_tx.send(());
        let satisfied = result_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("bounded gate observation");
        observer.join().expect("observer thread");

        assert!(!reached, "the proxy-only fixture must remain STARTED");
        assert!(
            satisfied,
            "wait_state left the host member unregistered, stranding the STW round"
        );
    }
}
