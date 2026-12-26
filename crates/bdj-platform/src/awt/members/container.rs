//! The members of the container class that are written in Java.

use bdj_corelib::emitter::{ACCESS_PROTECTED, ACCESS_PUBLIC};

use crate::table::Delegates;

pub static CONTAINER: Delegates = Delegates {
    helper: "java/awt/ContainerExt",
    members: &[
        (ACCESS_PUBLIC, "add", "(Ljava/awt/Component;)Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "add", "(Ljava/awt/Component;I)Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "add", "(Ljava/lang/String;Ljava/awt/Component;)Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "add", "(Ljava/awt/Component;Ljava/lang/Object;)V"),
        (ACCESS_PUBLIC, "add", "(Ljava/awt/Component;Ljava/lang/Object;I)V"),
        (ACCESS_PROTECTED, "addImpl", "(Ljava/awt/Component;Ljava/lang/Object;I)V"),
        (ACCESS_PUBLIC, "remove", "(Ljava/awt/Component;)V"),
        (ACCESS_PUBLIC, "remove", "(I)V"),
        (ACCESS_PUBLIC, "removeAll", "()V"),
        (ACCESS_PUBLIC, "areFocusTraversalKeysSet", "(I)Z"),
        (ACCESS_PUBLIC, "countComponents", "()I"),
        (ACCESS_PUBLIC, "doLayout", "()V"),
        (ACCESS_PUBLIC, "findComponentAt", "(II)Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "findComponentAt", "(Ljava/awt/Point;)Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "getAlignmentX", "()F"),
        (ACCESS_PUBLIC, "getAlignmentY", "()F"),
        (ACCESS_PUBLIC, "getComponentAt", "(Ljava/awt/Point;)Ljava/awt/Component;"),
        (ACCESS_PUBLIC, "getComponentZOrder", "(Ljava/awt/Component;)I"),
        (ACCESS_PUBLIC, "getContainerListeners", "()[Ljava/awt/event/ContainerListener;"),
        (ACCESS_PUBLIC, "getInsets", "()Ljava/awt/Insets;"),
        (ACCESS_PUBLIC, "getListeners", "(Ljava/lang/Class;)[Ljava/util/EventListener;"),
        (ACCESS_PUBLIC, "getPreferredSize", "()Ljava/awt/Dimension;"),
        (ACCESS_PUBLIC, "getMinimumSize", "()Ljava/awt/Dimension;"),
        (ACCESS_PUBLIC, "getMaximumSize", "()Ljava/awt/Dimension;"),
        (ACCESS_PUBLIC, "insets", "()Ljava/awt/Insets;"),
        (ACCESS_PUBLIC, "invalidate", "()V"),
        (ACCESS_PUBLIC, "isFocusCycleRoot", "()Z"),
        (ACCESS_PUBLIC, "isFocusCycleRoot", "(Ljava/awt/Container;)Z"),
        (ACCESS_PUBLIC, "setFocusCycleRoot", "(Z)V"),
        (ACCESS_PUBLIC, "setFocusTraversalKeys", "(ILjava/util/Set;)V"),
        (ACCESS_PUBLIC, "list", "(Ljava/io/PrintStream;I)V"),
        (ACCESS_PUBLIC, "list", "(Ljava/io/PrintWriter;I)V"),
        (ACCESS_PROTECTED, "paramString", "()Ljava/lang/String;"),
        (ACCESS_PROTECTED, "processContainerEvent", "(Ljava/awt/event/ContainerEvent;)V"),
        (ACCESS_PROTECTED, "processEvent", "(Ljava/awt/AWTEvent;)V"),
        (ACCESS_PUBLIC, "transferFocusDownCycle", "()V"),
        (ACCESS_PUBLIC, "validate", "()V"),
        (ACCESS_PROTECTED, "validateTree", "()V"),
    ],
};
