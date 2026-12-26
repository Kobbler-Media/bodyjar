//! Frames for the references Rust code holds. Every reference a native or the host gets
//! is kept until its frame ends: a native's when it returns, the host's with
//! [`Machine::local_frame`]. Loops over many objects open one per turn.

use crate::error::{JavaFault, VmError};
use crate::interp::Machine;
use crate::mem::JRef;
use crate::native::NativeCtx;
use crate::values::Value;

/// A result that may leave a frame: the references in it move to the frame around it.
pub trait Carried {
    /// Call `keep` with every reference in `self`.
    fn refs(&self, keep: &mut dyn FnMut(JRef));
}

macro_rules! no_refs {
    ($($t:ty),*) => {
        $(impl Carried for $t {
            fn refs(&self, _: &mut dyn FnMut(JRef)) {}
        })*
    };
}
no_refs!((), bool, u8, u16, i32, u32, i64, u64, usize, f32, f64, String);

impl Carried for JRef {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        keep(*self);
    }
}

impl Carried for Value {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        if let Value::Ref(r) = self {
            keep(*r);
        }
    }
}

impl Carried for VmError {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        if let VmError::Thrown(t) = self {
            t.obj.refs(keep);
        }
    }
}

impl Carried for JavaFault {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        if let JavaFault::Thrown(t) = self {
            t.obj.refs(keep);
        }
    }
}

impl<T: Carried> Carried for Option<T> {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        self.iter().for_each(|v| v.refs(keep));
    }
}

impl<T: Carried> Carried for Vec<T> {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        self.iter().for_each(|v| v.refs(keep));
    }
}

impl<A: Carried, B: Carried> Carried for (A, B) {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        self.0.refs(keep);
        self.1.refs(keep);
    }
}

impl<T: Carried, E: Carried> Carried for Result<T, E> {
    fn refs(&self, keep: &mut dyn FnMut(JRef)) {
        match self {
            Ok(v) => v.refs(keep),
            Err(e) => e.refs(keep),
        }
    }
}

/// A frame opened with [`Machine::open_host_frame`].
#[must_use]
pub struct HostFrame(crate::mem::LocalsMark);

impl Machine {
    /// Start a frame that a scope of the host's ends, where [`Self::local_frame`]'s
    /// closure does not fit. Frames end in the reverse order.
    pub fn open_host_frame(&mut self) -> HostFrame {
        HostFrame(self.mem.open_locals(true))
    }

    /// End `frame`, letting go of every reference taken in it.
    pub fn close_host_frame(&mut self, frame: HostFrame) {
        self.mem.close_locals(frame.0);
    }

    /// Run `f` in a frame of its own: the references it gets are let go when it returns,
    /// except those in its result.
    pub fn local_frame<T: Carried>(&mut self, f: impl FnOnce(&mut Machine) -> T) -> T {
        let mark = self.mem.open_locals(true);
        let result = f(self);
        self.mem.close_locals(mark);
        self.carry(&result);
        result
    }

    /// Keep what `result` refers to in the running frame.
    #[inline]
    pub(crate) fn carry<T: Carried>(&self, result: &T) {
        result.refs(&mut |r| self.mem.record(r));
    }

    pub(crate) fn carry_all(&self, values: &[Value]) {
        values.iter().for_each(|v| self.carry(v));
    }

    /// Keep `r`, which came out of a table something else may take it from, until the
    /// running native returns.
    pub fn keep_local(&self, r: JRef) -> JRef {
        self.mem.keep(r);
        r
    }

    /// The most references Rust code held at once since the last call; only counted in
    /// builds with debug assertions.
    pub fn take_most_locals(&self) -> usize {
        self.mem.take_most_locals()
    }

    /// How many references the running Rust code holds.
    pub fn local_count(&self) -> usize {
        self.mem.local_count()
    }
}

impl NativeCtx<'_> {
    /// [`Machine::local_frame`] inside a native.
    pub fn local_frame<T: Carried>(&mut self, f: impl FnOnce(&mut NativeCtx<'_>) -> T) -> T {
        let mark = self.machine().mem.open_locals(true);
        let result = f(self);
        self.machine().mem.close_locals(mark);
        self.machine().carry(&result);
        result
    }
}
