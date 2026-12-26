//! The members of the screen and cursor classes that are written in Java.

use bdj_corelib::emitter::{ACCESS_PROTECTED, ACCESS_PUBLIC, ACCESS_STATIC};

use crate::table::Delegates;

pub static CONFIGURATION: Delegates = Delegates {
    helper: "java/awt/ScreenExt",
    members: &[
        (ACCESS_PUBLIC, "createCompatibleImage", "(III)Ljava/awt/image/BufferedImage;"),
        (ACCESS_PUBLIC, "getColorModel", "(I)Ljava/awt/image/ColorModel;"),
    ],
};

pub static DEVICE: Delegates = Delegates {
    helper: "java/awt/ScreenExt",
    members: &[
        (ACCESS_PUBLIC, "isDisplayChangeSupported", "()Z"),
    ],
};

pub static ENVIRONMENT: Delegates = Delegates {
    helper: "java/awt/ScreenExt",
    members: &[
        (ACCESS_PUBLIC, "createGraphics", "(Ljava/awt/image/BufferedImage;)Ljava/awt/Graphics2D;"),
        (ACCESS_PUBLIC, "getAllFonts", "()[Ljava/awt/Font;"),
        (ACCESS_PUBLIC, "getAvailableFontFamilyNames", "(Ljava/util/Locale;)[Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getCenterPoint", "()Ljava/awt/Point;"),
        (ACCESS_PUBLIC, "getMaximumWindowBounds", "()Ljava/awt/Rectangle;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "isHeadless", "()Z"),
        (ACCESS_PUBLIC, "isHeadlessInstance", "()Z"),
    ],
};

pub static CURSOR: Delegates = Delegates {
    helper: "java/awt/CursorExt",
    members: &[
        (ACCESS_PUBLIC, "<init>", "(I)V"),
        (ACCESS_PROTECTED, "<init>", "(Ljava/lang/String;)V"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getDefaultCursor", "()Ljava/awt/Cursor;"),
        (ACCESS_PUBLIC, "getName", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getPredefinedCursor", "(I)Ljava/awt/Cursor;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getSystemCustomCursor", "(Ljava/lang/String;)Ljava/awt/Cursor;"),
        (ACCESS_PUBLIC, "toString", "()Ljava/lang/String;"),
    ],
};
