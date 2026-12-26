//! The members of the font classes that are written in Java.

use bdj_corelib::emitter::{ACCESS_PROTECTED, ACCESS_PUBLIC, ACCESS_STATIC};

use crate::table::Delegates;

pub static FONT: Delegates = Delegates {
    helper: "java/awt/FontExt",
    members: &[
        (ACCESS_PROTECTED, "<init>", "(Ljava/awt/Font;)V"),
        (ACCESS_PUBLIC, "canDisplay", "(C)Z"),
        (ACCESS_PUBLIC, "canDisplay", "(I)Z"),
        (ACCESS_PUBLIC, "canDisplayUpTo", "(Ljava/lang/String;)I"),
        (ACCESS_PUBLIC, "canDisplayUpTo", "([CII)I"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "createFont", "(ILjava/io/File;)Ljava/awt/Font;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "createFont", "(ILjava/io/InputStream;)Ljava/awt/Font;"),
        (ACCESS_PUBLIC, "deriveFont", "(F)Ljava/awt/Font;"),
        (ACCESS_PUBLIC, "deriveFont", "(I)Ljava/awt/Font;"),
        (ACCESS_PUBLIC, "deriveFont", "(IF)Ljava/awt/Font;"),
        (ACCESS_PUBLIC, "equals", "(Ljava/lang/Object;)Z"),
        (ACCESS_PUBLIC, "getFamily", "(Ljava/util/Locale;)Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getFontName", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getFontName", "(Ljava/util/Locale;)Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getMissingGlyphCode", "()I"),
        (ACCESS_PUBLIC, "getPSName", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getSize2D", "()F"),
        (ACCESS_PUBLIC, "hasLayoutAttributes", "()Z"),
        (ACCESS_PUBLIC, "hasUniformLineMetrics", "()Z"),
        (ACCESS_PUBLIC, "hashCode", "()I"),
        (ACCESS_PUBLIC, "isTransformed", "()Z"),
        (ACCESS_PUBLIC, "toString", "()Ljava/lang/String;"),
    ],
};

pub static METRICS: Delegates = Delegates {
    helper: "java/awt/FontExt",
    members: &[
        (ACCESS_PUBLIC, "hasUniformLineMetrics", "()Z"),
    ],
};
