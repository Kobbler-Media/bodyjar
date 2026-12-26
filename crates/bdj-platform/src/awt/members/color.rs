//! The members of the colour classes that are written in Java.

use bdj_corelib::emitter::{ACCESS_PUBLIC, ACCESS_STATIC};

use crate::table::Delegates;

pub static COLOR: Delegates = Delegates {
    helper: "java/awt/ColorExt",
    members: &[
        (ACCESS_PUBLIC | ACCESS_STATIC, "HSBtoRGB", "(FFF)I"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "RGBtoHSB", "(III[F)[F"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getHSBColor", "(FFF)Ljava/awt/Color;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getColor", "(Ljava/lang/String;)Ljava/awt/Color;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getColor", "(Ljava/lang/String;Ljava/awt/Color;)Ljava/awt/Color;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getColor", "(Ljava/lang/String;I)Ljava/awt/Color;"),
        (ACCESS_PUBLIC, "getColorComponents", "([F)[F"),
        (ACCESS_PUBLIC, "getComponents", "([F)[F"),
        (ACCESS_PUBLIC, "getRGBColorComponents", "([F)[F"),
        (ACCESS_PUBLIC, "getRGBComponents", "([F)[F"),
        (ACCESS_PUBLIC, "getTransparency", "()I"),
    ],
};
