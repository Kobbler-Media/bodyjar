//! The members of the event classes that are written in Java.

use bdj_corelib::emitter::{ACCESS_PUBLIC, ACCESS_STATIC};

use crate::table::Delegates;

pub static AWT_EVENT: Delegates = Delegates {
    helper: "java/awt/AWTEventExt",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC, "toString", "()Ljava/lang/String;"),
    ],
};

pub static ACTION: Delegates = Delegates {
    helper: "java/awt/event/EventText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getWhen", "()J"),
    ],
};

pub static ITEM: Delegates = Delegates {
    helper: "java/awt/event/EventText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
    ],
};

pub static COMPONENT: Delegates = Delegates {
    helper: "java/awt/event/EventText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
    ],
};

pub static CONTAINER: Delegates = Delegates {
    helper: "java/awt/event/EventText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
    ],
};

pub static FOCUS_EVENT: Delegates = Delegates {
    helper: "java/awt/event/EventText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
    ],
};

pub static INPUT: Delegates = Delegates {
    helper: "java/awt/event/Modifiers",
    members: &[
        (ACCESS_PUBLIC, "getModifiers", "()I"),
        (ACCESS_PUBLIC, "getModifiersEx", "()I"),
        (ACCESS_PUBLIC, "isShiftDown", "()Z"),
        (ACCESS_PUBLIC, "isControlDown", "()Z"),
        (ACCESS_PUBLIC, "isMetaDown", "()Z"),
        (ACCESS_PUBLIC, "isAltDown", "()Z"),
        (ACCESS_PUBLIC, "isAltGraphDown", "()Z"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getModifiersExText", "(I)Ljava/lang/String;"),
    ],
};

pub static KEY: Delegates = Delegates {
    helper: "java/awt/event/KeyNames",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getKeyText", "(I)Ljava/lang/String;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getKeyModifiersText", "(I)Ljava/lang/String;"),
    ],
};

pub static MOUSE_EVENT: Delegates = Delegates {
    helper: "java/awt/event/MouseText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC, "getLocationOnScreen", "()Ljava/awt/Point;"),
        (ACCESS_PUBLIC | ACCESS_STATIC, "getMouseModifiersText", "(I)Ljava/lang/String;"),
    ],
};

pub static PAINT: Delegates = Delegates {
    helper: "java/awt/event/EventText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
    ],
};

pub static WINDOW_EVENT: Delegates = Delegates {
    helper: "java/awt/event/EventText",
    members: &[
        (ACCESS_PUBLIC, "paramString", "()Ljava/lang/String;"),
    ],
};
