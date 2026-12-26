//! Holding a machine as one of its threads.
//!
//! A collection waits for every member to park. Threads of the host come and go, so one belongs to
//! the machine only while it holds the world the machine lives in.

use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, MutexGuard};

use bdj_vm::thread::ThreadId;
use bdj_vm::{HostFrame, Machine};

/// Something that owns a machine and is shared between threads of the host.
pub trait World {
    /// The machine, and the Java thread that stands for whoever holds the world.
    fn machine(&mut self) -> (&mut Machine, ThreadId);
}

/// The locked world, with the calling thread attached to its machine. References taken
/// under a lease are only good until it ends, unless the session retains them.
pub struct Lease<'a, W: World> {
    world: MutexGuard<'a, W>,
    joined: bool,
    frame: Option<HostFrame>,
}

/// Lock `world` and join its machine for as long as the lease lives.
pub fn lease<W: World>(world: &Mutex<W>) -> Lease<'_, W> {
    let mut world = world.lock().unwrap_or_else(|e| e.into_inner());
    let (machine, thread) = world.machine();
    let threads = machine.thread_table();
    let joined = threads.current().is_none();
    if joined {
        threads.attach_id(thread);
        let gate = machine.stw_gate();
        gate.join_session();
        // A collection may already be past its wait for members.
        gate.poll();
    }
    let frame = Some(world.machine().0.open_host_frame());
    Lease { world, joined, frame }
}

impl<W: World> Deref for Lease<'_, W> {
    type Target = W;

    fn deref(&self) -> &W {
        &self.world
    }
}

impl<W: World> DerefMut for Lease<'_, W> {
    fn deref_mut(&mut self) -> &mut W {
        &mut self.world
    }
}

impl<W: World> Drop for Lease<'_, W> {
    fn drop(&mut self) {
        let machine = self.world.machine().0;
        self.frame.take().into_iter().for_each(|frame| machine.close_host_frame(frame));
        if self.joined {
            machine.detach_current_thread();
        }
    }
}
