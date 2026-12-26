package java.awt;

import java.awt.event.AWTEventListener;
import java.awt.event.InputEvent;
import java.util.HashMap;

/** Members of Toolkit. */
final class ToolkitExt {
    private ToolkitExt() {}

    static EventQueue getSystemEventQueue(Toolkit self) {
        return self.getSystemEventQueueImpl();
    }

    static EventQueue getSystemEventQueueImpl(Toolkit self) {
        return EventQueue.system();
    }

    static void addAWTEventListener(Toolkit self, AWTEventListener l, long mask) {
        EventWatchers.add(l, mask);
    }

    static void removeAWTEventListener(Toolkit self, AWTEventListener l) {
        EventWatchers.remove(l);
    }

    static synchronized Object getDesktopProperty(Toolkit self, String name) {
        if (self.desktopProperties == null) {
            self.desktopProperties = new HashMap();
            self.initializeDesktopProperties();
        }
        Object value = self.desktopProperties.get(name);
        return value == null ? self.lazilyLoadDesktopProperty(name) : value;
    }

    static synchronized void setDesktopProperty(Toolkit self, String name, Object value) {
        if (self.desktopProperties == null) self.desktopProperties = new HashMap();
        self.desktopProperties.put(name, value);
    }

    static void initializeDesktopProperties(Toolkit self) {}

    static Object lazilyLoadDesktopProperty(Toolkit self, String name) {
        return null;
    }

    static Insets getScreenInsets(Toolkit self, GraphicsConfiguration configuration) {
        return new Insets(0, 0, 0, 0);
    }

    /** There is no pointer to give a shape to. */
    static Dimension getBestCursorSize(Toolkit self, int width, int height) {
        return new Dimension();
    }

    static Cursor createCustomCursor(Toolkit self, Image image, Point hotSpot, String name) {
        return new Cursor(name);
    }

    static int getMenuShortcutKeyMask(Toolkit self) {
        return InputEvent.CTRL_MASK;
    }

    static boolean getLockingKeyState(Toolkit self, int key) {
        throw new UnsupportedOperationException("a remote control has no locking keys");
    }

    static void setLockingKeyState(Toolkit self, int key, boolean on) {
        throw new UnsupportedOperationException("a remote control has no locking keys");
    }

    static boolean isFrameStateSupported(Toolkit self, int state) {
        return state == Frame.NORMAL;
    }

    static boolean isDynamicLayoutActive(Toolkit self) {
        return false;
    }

    static boolean isDynamicLayoutSet(Toolkit self) {
        return false;
    }

    static void setDynamicLayout(Toolkit self, boolean dynamic) {}

    static Container getNativeContainer(Component c) {
        return null;
    }
}
