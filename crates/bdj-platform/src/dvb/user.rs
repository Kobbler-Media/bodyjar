//! The player settings behind `org.dvb.user.UserPreferenceManager`.

use std::sync::Arc;

use bdj_vm::{Machine, Value};

use crate::bluray::nav;
use crate::natutil::int_arg;
use crate::navigator::Reg;
use crate::session::Session;

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    machine.with_natives(|r| {
        r.register("org/dvb/user/UserPreferenceManager", "setting", "(I)I", move |args, _| {
            let value = nav(&session).map_or(-1, |n| {
                n.lock().unwrap_or_else(|e| e.into_inner()).read_reg(Reg::Psr, int_arg(args, 0))
            });
            Ok(Some(Value::Int(value)))
        });
    });
}
