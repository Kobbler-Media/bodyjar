//! `HEmulatedGraphicsConfiguration` and `HEmulatedGraphicsDevice`: a configuration shown as
//! it is, since every one is available natively.

use crate::table::{m, nop, prot, ClassDef, Ret};
use bdj_vm::native::NativeCtx;
use bdj_vm::Value;

use crate::session::Session;

use super::modes::set_current;
use super::template::template_for;

const TEMPLATE: &str = "()Lorg/havi/ui/HGraphicsConfigTemplate;";

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class("org/havi/ui/HEmulatedGraphicsConfiguration", "org/havi/ui/HGraphicsConfiguration")
        .methods(&[
            prot("<init>", "()V", nop),
            m("getConfigTemplate", TEMPLATE, own_template),
            m("getEmulation", TEMPLATE, own_template),
            m("getImplementation", TEMPLATE, own_template),
        ]),
    ClassDef::abstract_class("org/havi/ui/HEmulatedGraphicsDevice", "org/havi/ui/HGraphicsDevice").methods(&[
        prot("<init>", "()V", nop),
        m("setGraphicsConfiguration", "(Lorg/havi/ui/HEmulatedGraphicsConfiguration;)Z", set_current),
    ]),
];

fn own_template(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    template_for(a, c, "org/havi/ui/HGraphicsConfigTemplate")
}
