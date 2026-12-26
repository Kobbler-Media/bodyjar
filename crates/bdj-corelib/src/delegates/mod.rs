//! Members of the natively built classes whose bodies are Java.
//!
//! Each table names a class, the helper compiled from `java/src`, and the members forwarded to it.
//! The helper's methods are static and take the receiver first; a constructor's body is `init`.

mod lang;
mod util;

use crate::emitter::{ClassBuilder, ACCESS_PUBLIC, ACCESS_STATIC};

struct Delegates {
    class: &'static str,
    helper: &'static str,
    /// Extra flags on every instance member.
    access: u16,
    instance: &'static [(&'static str, &'static str)],
    statics: &'static [(&'static str, &'static str)],
}

pub fn declare(b: &mut ClassBuilder, class: &str) {
    for table in [lang::TABLES, util::TABLES].into_iter().flatten().filter(|t| t.class == class) {
        for (name, desc) in table.instance {
            b.delegate(ACCESS_PUBLIC | table.access, class, name, desc, table.helper);
        }
        for (name, desc) in table.statics {
            b.delegate(ACCESS_PUBLIC | ACCESS_STATIC, class, name, desc, table.helper);
        }
    }
}
