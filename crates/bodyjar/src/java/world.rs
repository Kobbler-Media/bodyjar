//! The machine, shared between the title's thread and the pointer's.

use std::sync::{Arc, Mutex, PoisonError};

use bdj_platform::harness::Harness;
use bdj_platform::lease::{self, lease};
use bdj_platform::pointer::Host;
use bdj_platform::session::Session;
use bdj_vm::thread::ThreadId;
use bdj_vm::Machine;

pub(super) struct World {
    harness: Harness,
    thread: ThreadId,
}

impl World {
    pub fn new(mut harness: Harness) -> Self {
        let thread = harness.machine.attach_current_thread("main");
        harness.machine.detach_current_thread();
        Self { harness, thread }
    }
}

impl lease::World for World {
    fn machine(&mut self) -> (&mut Machine, ThreadId) {
        (&mut self.harness.machine, self.thread)
    }
}

/// Empty before a title was started and after it ended.
#[derive(Clone, Default)]
pub(super) struct SharedWorld(Arc<Mutex<Option<Arc<Mutex<World>>>>>);

impl SharedWorld {
    pub fn open(&self, world: World) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(Mutex::new(world)));
    }

    pub fn close(&self) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
    }

    /// Runs something on the machine; false if there is none.
    pub fn with(&self, act: impl FnOnce(&mut Harness)) -> bool {
        let world = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some(world) = world else { return false };
        act(&mut lease(&world).harness);
        true
    }
}

impl Host for SharedWorld {
    fn with(&self, run: &mut dyn FnMut(&mut Machine, &Session)) -> bool {
        self.with(|harness| {
            let session = harness.session.clone();
            run(&mut harness.machine, &session);
        })
    }
}
