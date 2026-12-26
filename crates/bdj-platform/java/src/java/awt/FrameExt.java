package java.awt;

/** Members of Frame. They only keep what they are given: a disc has no desktop to show frames on. */
final class FrameExt {
    private FrameExt() {}

    static void init(Frame self, String title) {
        self.setUp();
        self.title = title;
    }

    static void init(Frame self, GraphicsConfiguration configuration) {
        self.setUp();
    }

    static void init(Frame self, String title, GraphicsConfiguration configuration) {
        init(self, title);
    }

    static String getTitle(Frame self) {
        return self.title == null ? "" : self.title;
    }

    static void setTitle(Frame self, String title) {
        self.title = title;
    }

    static Image getIconImage(Frame self) {
        return self.icon;
    }

    static void setIconImage(Frame self, Image icon) {
        self.icon = icon;
    }

    static boolean isResizable(Frame self) {
        return !self.fixedSize;
    }

    static void setResizable(Frame self, boolean resizable) {
        self.fixedSize = !resizable;
    }

    static boolean isUndecorated(Frame self) {
        return self.undecorated;
    }

    static void setUndecorated(Frame self, boolean undecorated) {
        self.undecorated = undecorated;
    }

    static int getState(Frame self) {
        return self.state & Frame.ICONIFIED;
    }

    static void setState(Frame self, int state) {
        self.state = self.state & ~Frame.ICONIFIED | state & Frame.ICONIFIED;
    }

    static int getExtendedState(Frame self) {
        return self.state;
    }

    static void setExtendedState(Frame self, int state) {
        self.state = state;
    }

    static Rectangle getMaximizedBounds(Frame self) {
        return self.maximizedBounds;
    }

    static void setMaximizedBounds(Frame self, Rectangle bounds) {
        self.maximizedBounds = bounds;
    }

    static int getCursorType(Frame self) {
        return self.cursor == null ? Frame.DEFAULT_CURSOR : self.cursor.getType();
    }

    static void setCursor(Frame self, int type) {
        self.setCursor(Cursor.getPredefinedCursor(type));
    }

    static String paramString(Frame self) {
        return ContainerExt.paramString(self) + ",title=" + self.getTitle() + (self.isResizable() ? ",resizable" : "")
            + (self.getState() == Frame.ICONIFIED ? ",iconified" : ",normal");
    }
}
