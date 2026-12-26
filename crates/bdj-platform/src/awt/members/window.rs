//! The members of the window classes that are written in Java.

use bdj_corelib::emitter::{ACCESS_PROTECTED, ACCESS_PUBLIC};

use crate::table::Delegates;

pub static WINDOW: Delegates = Delegates {
    helper: "java/awt/WindowExt",
    members: &[
        (ACCESS_PUBLIC, "<init>", "(Ljava/awt/Frame;)V"),
        (ACCESS_PUBLIC, "<init>", "(Ljava/awt/Window;)V"),
        (ACCESS_PUBLIC, "<init>", "(Ljava/awt/Window;Ljava/awt/GraphicsConfiguration;)V"),
        (ACCESS_PUBLIC, "addWindowFocusListener", "(Ljava/awt/event/WindowFocusListener;)V"),
        (ACCESS_PUBLIC, "addWindowStateListener", "(Ljava/awt/event/WindowStateListener;)V"),
        (ACCESS_PUBLIC, "removeWindowFocusListener", "(Ljava/awt/event/WindowFocusListener;)V"),
        (ACCESS_PUBLIC, "removeWindowStateListener", "(Ljava/awt/event/WindowStateListener;)V"),
        (ACCESS_PUBLIC, "getWindowFocusListeners", "()[Ljava/awt/event/WindowFocusListener;"),
        (ACCESS_PUBLIC, "getWindowListeners", "()[Ljava/awt/event/WindowListener;"),
        (ACCESS_PUBLIC, "getWindowStateListeners", "()[Ljava/awt/event/WindowStateListener;"),
        (ACCESS_PUBLIC, "getListeners", "(Ljava/lang/Class;)[Ljava/util/EventListener;"),
        (ACCESS_PUBLIC, "getFocusCycleRootAncestor", "()Ljava/awt/Container;"),
        (ACCESS_PUBLIC, "getFocusOwner", "()Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "getMostRecentFocusOwner", "()Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "getFocusableWindowState", "()Z"),
        (ACCESS_PUBLIC, "setFocusableWindowState", "(Z)V"),
        (ACCESS_PUBLIC, "isFocusableWindow", "()Z"),
        (ACCESS_PUBLIC, "getGraphicsConfiguration", "()Ljava/awt/GraphicsConfiguration;"),
        (ACCESS_PUBLIC, "getOwnedWindows", "()[Ljava/awt/Window;"),
        (ACCESS_PUBLIC, "getOwner", "()Ljava/awt/Window;"),
        (ACCESS_PUBLIC, "getWarningString", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC, "isActive", "()Z"),
        (ACCESS_PUBLIC, "isFocused", "()Z"),
        (ACCESS_PUBLIC, "isFocusCycleRoot", "()Z"),
        (ACCESS_PUBLIC, "setFocusCycleRoot", "(Z)V"),
        (ACCESS_PUBLIC, "setLocationRelativeTo", "(Ljava/awt/Component;)V"),
        (ACCESS_PROTECTED, "processEvent", "(Ljava/awt/AWTEvent;)V"),
        (ACCESS_PROTECTED, "processWindowEvent", "(Ljava/awt/event/WindowEvent;)V"),
        (ACCESS_PROTECTED, "processWindowFocusEvent", "(Ljava/awt/event/WindowEvent;)V"),
        (ACCESS_PROTECTED, "processWindowStateEvent", "(Ljava/awt/event/WindowEvent;)V"),
    ],
};

pub static FRAME: Delegates = Delegates {
    helper: "java/awt/FrameExt",
    members: &[
        (ACCESS_PUBLIC, "<init>", "(Ljava/lang/String;)V"),
        (ACCESS_PUBLIC, "<init>", "(Ljava/awt/GraphicsConfiguration;)V"),
        (ACCESS_PUBLIC, "<init>", "(Ljava/lang/String;Ljava/awt/GraphicsConfiguration;)V"),
        (ACCESS_PUBLIC, "getTitle", "()Ljava/lang/String;"),
        (ACCESS_PUBLIC, "setTitle", "(Ljava/lang/String;)V"),
        (ACCESS_PUBLIC, "getIconImage", "()Ljava/awt/Image;"),
        (ACCESS_PUBLIC, "setIconImage", "(Ljava/awt/Image;)V"),
        (ACCESS_PUBLIC, "isResizable", "()Z"),
        (ACCESS_PUBLIC, "setResizable", "(Z)V"),
        (ACCESS_PUBLIC, "isUndecorated", "()Z"),
        (ACCESS_PUBLIC, "setUndecorated", "(Z)V"),
        (ACCESS_PUBLIC, "getState", "()I"),
        (ACCESS_PUBLIC, "setState", "(I)V"),
        (ACCESS_PUBLIC, "getExtendedState", "()I"),
        (ACCESS_PUBLIC, "setExtendedState", "(I)V"),
        (ACCESS_PUBLIC, "getMaximizedBounds", "()Ljava/awt/Rectangle;"),
        (ACCESS_PUBLIC, "setMaximizedBounds", "(Ljava/awt/Rectangle;)V"),
        (ACCESS_PUBLIC, "getCursorType", "()I"),
        (ACCESS_PUBLIC, "setCursor", "(I)V"),
        (ACCESS_PROTECTED, "paramString", "()Ljava/lang/String;"),
    ],
};
