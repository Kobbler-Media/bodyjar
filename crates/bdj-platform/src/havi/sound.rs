//! `HSound` as the widgets use it. The class itself is in `java/src/org/havi/ui`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::JavaFault;

use crate::gui::queue;

pub const DESC: &str = "Lorg/havi/ui/HSound;";

/// Play a sound if there is one.
pub fn play(c: &mut NativeCtx<'_>, sound: JRef) -> Result<(), JavaFault> {
    call(c, sound, "play")
}

/// Cut a sound short if there is one.
pub fn stop(c: &mut NativeCtx<'_>, sound: JRef) -> Result<(), JavaFault> {
    call(c, sound, "stop")
}

fn call(c: &mut NativeCtx<'_>, sound: JRef, method: &str) -> Result<(), JavaFault> {
    if sound.is_null() {
        return Ok(());
    }
    queue::call_void(c.machine(), sound, method, "()V", &[])
}
