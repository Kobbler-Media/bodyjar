//! The members of the toolkit class that are written in Java.

use bdj_corelib::emitter::{ACCESS_PROTECTED, ACCESS_PUBLIC, ACCESS_STATIC};

use crate::table::Delegates;

pub static TOOLKIT: Delegates = Delegates {
    helper: "java/awt/ToolkitExt",
    members: &[
        (ACCESS_PUBLIC, "addAWTEventListener", "(Ljava/awt/event/AWTEventListener;J)V"),
        (ACCESS_PUBLIC, "removeAWTEventListener", "(Ljava/awt/event/AWTEventListener;)V"),
        (ACCESS_PUBLIC, "createCustomCursor", "(Ljava/awt/Image;Ljava/awt/Point;Ljava/lang/String;)Ljava/awt/Cursor;"),
        (ACCESS_PUBLIC, "getBestCursorSize", "(II)Ljava/awt/Dimension;"),
        (ACCESS_PUBLIC, "getDesktopProperty", "(Ljava/lang/String;)Ljava/lang/Object;"),
        (ACCESS_PROTECTED, "setDesktopProperty", "(Ljava/lang/String;Ljava/lang/Object;)V"),
        (ACCESS_PROTECTED, "lazilyLoadDesktopProperty", "(Ljava/lang/String;)Ljava/lang/Object;"),
        (ACCESS_PROTECTED, "initializeDesktopProperties", "()V"),
        (ACCESS_PUBLIC, "getLockingKeyState", "(I)Z"),
        (ACCESS_PUBLIC, "setLockingKeyState", "(IZ)V"),
        (ACCESS_PUBLIC, "getMenuShortcutKeyMask", "()I"),
        (ACCESS_PROTECTED | ACCESS_STATIC, "getNativeContainer", "(Ljava/awt/Component;)Ljava/awt/Container;"),
        (ACCESS_PUBLIC, "getScreenInsets", "(Ljava/awt/GraphicsConfiguration;)Ljava/awt/Insets;"),
        (ACCESS_PUBLIC, "getSystemEventQueue", "()Ljava/awt/EventQueue;"),
        (ACCESS_PROTECTED, "getSystemEventQueueImpl", "()Ljava/awt/EventQueue;"),
        (ACCESS_PUBLIC, "isDynamicLayoutActive", "()Z"),
        (ACCESS_PROTECTED, "isDynamicLayoutSet", "()Z"),
        (ACCESS_PUBLIC, "setDynamicLayout", "(Z)V"),
        (ACCESS_PUBLIC, "isFrameStateSupported", "(I)Z"),
    ],
};
