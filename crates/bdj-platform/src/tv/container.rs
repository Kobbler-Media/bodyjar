//! `javax.tv.graphics.TVContainer`.

use bdj_vm::Value;

use crate::bean::non_null;
use crate::natutil;
use crate::table::{m, nop, stat, ClassDef};

const FACTORY: &str = "org/havi/ui/HSceneFactory";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class("javax/tv/graphics/TVContainer", "java/lang/Object")
    .methods(&[
        m("<init>", "()V", nop),
        stat("getRootContainer", "(Ljavax/tv/xlet/XletContext;)Ljava/awt/Container;", |a, c, _| {
            non_null(a, 0)?;
            let factory = c
                .machine()
                .invoke_static(FACTORY, "getInstance", "()Lorg/havi/ui/HSceneFactory;", &[])
                .map_err(natutil::jf)?;
            let Some(Value::Ref(factory)) = factory else { return Ok(factory) };
            c.call_method(factory, "getDefaultHScene", "()Lorg/havi/ui/HScene;", &[]).map(Some)
        }),
    ])];
