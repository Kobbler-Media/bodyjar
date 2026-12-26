//! The members of the image classes that are written in Java.

use bdj_corelib::emitter::ACCESS_PUBLIC;

use crate::table::Delegates;

pub static BUFFERED_IMAGE: Delegates = Delegates {
    helper: "java/awt/image/BufferedImageExt",
    members: &[
        (ACCESS_PUBLIC, "<init>", "(III)V"),
        (ACCESS_PUBLIC, "<init>", "(IIILjava/awt/image/IndexColorModel;)V"),
        (ACCESS_PUBLIC, "coerceData", "(Z)V"),
        (ACCESS_PUBLIC, "getColorModel", "()Ljava/awt/image/ColorModel;"),
        (ACCESS_PUBLIC, "getMinX", "()I"),
        (ACCESS_PUBLIC, "getMinY", "()I"),
        (ACCESS_PUBLIC, "getProperty", "(Ljava/lang/String;)Ljava/lang/Object;"),
        (ACCESS_PUBLIC, "getPropertyNames", "()[Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getSources", "()Ljava/util/Vector;"),
        (ACCESS_PUBLIC, "getTransparency", "()I"),
        (ACCESS_PUBLIC, "isAlphaPremultiplied", "()Z"),
        (ACCESS_PUBLIC, "toString", "()Ljava/lang/String;"),
    ],
};
