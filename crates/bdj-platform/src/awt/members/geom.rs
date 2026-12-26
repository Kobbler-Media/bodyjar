//! The members of the geometry classes that are written in Java.

use bdj_corelib::emitter::{ACCESS_PUBLIC};

use crate::table::Delegates;

pub static POINT: Delegates = Delegates {
    helper: "java/awt/GeomExt",
    members: &[
        (ACCESS_PUBLIC, "getX", "()D"),
        (ACCESS_PUBLIC, "getY", "()D"),
        (ACCESS_PUBLIC, "setLocation", "(DD)V"),
    ],
};

pub static DIMENSION: Delegates = Delegates {
    helper: "java/awt/GeomExt",
    members: &[
        (ACCESS_PUBLIC, "getWidth", "()D"),
        (ACCESS_PUBLIC, "getHeight", "()D"),
        (ACCESS_PUBLIC, "setSize", "(DD)V"),
    ],
};

pub static INSETS: Delegates = Delegates {
    helper: "java/awt/GeomExt",
    members: &[
        (ACCESS_PUBLIC, "set", "(IIII)V"),
    ],
};

pub static RECTANGLE: Delegates = Delegates {
    helper: "java/awt/GeomExt",
    members: &[
        (ACCESS_PUBLIC, "getX", "()D"),
        (ACCESS_PUBLIC, "getY", "()D"),
        (ACCESS_PUBLIC, "getWidth", "()D"),
        (ACCESS_PUBLIC, "getHeight", "()D"),
        (ACCESS_PUBLIC, "add", "(Ljava/awt/Point;)V"),
        (ACCESS_PUBLIC, "move", "(II)V"),
        (ACCESS_PUBLIC, "resize", "(II)V"),
        (ACCESS_PUBLIC, "outcode", "(DD)I"),
        (ACCESS_PUBLIC, "setRect", "(DDDD)V"),
        (ACCESS_PUBLIC, "contains", "(DD)Z"),
        (ACCESS_PUBLIC, "contains", "(DDDD)Z"),
        (ACCESS_PUBLIC, "intersects", "(DDDD)Z"),
    ],
};

pub static POLYGON: Delegates = Delegates {
    helper: "java/awt/PolygonExt",
    members: &[
        (ACCESS_PUBLIC, "contains", "(DD)Z"),
        (ACCESS_PUBLIC, "contains", "(DDDD)Z"),
        (ACCESS_PUBLIC, "contains", "(Ljava/awt/Point;)Z"),
        (ACCESS_PUBLIC, "getBoundingBox", "()Ljava/awt/Rectangle;"),
        (ACCESS_PUBLIC, "inside", "(II)Z"),
        (ACCESS_PUBLIC, "intersects", "(DDDD)Z"),
        (ACCESS_PUBLIC, "invalidate", "()V"),
        (ACCESS_PUBLIC, "reset", "()V"),
    ],
};
