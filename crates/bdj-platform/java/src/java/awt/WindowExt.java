package java.awt;

import java.awt.event.*;
import java.util.EventListener;

/** Members of Window. No window is ever on the screen, so none is active or has the focus. */
final class WindowExt {
    private WindowExt() {}

    static void init(Window self, Frame owner) {
        init(self, (Window) owner);
    }

    static void init(Window self, Window owner, GraphicsConfiguration configuration) {
        init(self, owner);
    }

    static void init(Window self, Window owner) {
        self.setUp();
        if (owner == null) return;
        self.owner = owner;
        owner.owned = with(owner.owned, self);
    }

    private static Object[] with(Object[] list, Object item) {
        int n = list == null ? 0 : list.length;
        Object[] out = new Object[n + 1];
        for (int i = 0; i < n; i++) out[i] = list[i];
        out[n] = item;
        return out;
    }

    private static Object[] without(Object[] list, Object item) {
        for (int i = 0; list != null && i < list.length; i++) {
            if (list[i] != item) continue;
            Object[] out = new Object[list.length - 1];
            System.arraycopy(list, 0, out, 0, i);
            System.arraycopy(list, i + 1, out, i, out.length - i);
            return out;
        }
        return list;
    }

    static Window getOwner(Window self) {
        return self.owner;
    }

    static Window[] getOwnedWindows(Window self) {
        Window[] out = new Window[self.owned == null ? 0 : self.owned.length];
        for (int i = 0; i < out.length; i++) out[i] = (Window) self.owned[i];
        return out;
    }

    static void addWindowFocusListener(Window self, WindowFocusListener l) {
        if (l != null) self.windowFocusListeners = with(self.windowFocusListeners, l);
    }

    static void removeWindowFocusListener(Window self, WindowFocusListener l) {
        self.windowFocusListeners = without(self.windowFocusListeners, l);
    }

    static void addWindowStateListener(Window self, WindowStateListener l) {
        if (l != null) self.stateListeners = with(self.stateListeners, l);
    }

    static void removeWindowStateListener(Window self, WindowStateListener l) {
        self.stateListeners = without(self.stateListeners, l);
    }

    static WindowListener[] getWindowListeners(Window self) {
        return (WindowListener[]) ListenerArrays.of(self.windowListeners, WindowListener.class);
    }

    static WindowFocusListener[] getWindowFocusListeners(Window self) {
        return (WindowFocusListener[]) ListenerArrays.of(self.windowFocusListeners, WindowFocusListener.class);
    }

    static WindowStateListener[] getWindowStateListeners(Window self) {
        return (WindowStateListener[]) ListenerArrays.of(self.stateListeners, WindowStateListener.class);
    }

    static EventListener[] getListeners(Window self, Class type) {
        if (type == WindowListener.class) return self.getWindowListeners();
        if (type == WindowFocusListener.class) return self.getWindowFocusListeners();
        if (type == WindowStateListener.class) return self.getWindowStateListeners();
        return ContainerExt.getListeners(self, type);
    }

    static void processEvent(Window self, AWTEvent e) {
        if (!(e instanceof WindowEvent)) {
            ContainerExt.processEvent(self, e);
            return;
        }
        switch (e.getID()) {
            case WindowEvent.WINDOW_GAINED_FOCUS:
            case WindowEvent.WINDOW_LOST_FOCUS: self.processWindowFocusEvent((WindowEvent) e); break;
            case WindowEvent.WINDOW_STATE_CHANGED: self.processWindowStateEvent((WindowEvent) e); break;
            default: self.processWindowEvent((WindowEvent) e);
        }
    }

    static void processWindowEvent(Window self, WindowEvent e) {
        Object[] all = self.windowListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            WindowListener l = (WindowListener) all[i];
            switch (e.getID()) {
                case WindowEvent.WINDOW_OPENED: l.windowOpened(e); break;
                case WindowEvent.WINDOW_CLOSING: l.windowClosing(e); break;
                case WindowEvent.WINDOW_CLOSED: l.windowClosed(e); break;
                case WindowEvent.WINDOW_ICONIFIED: l.windowIconified(e); break;
                case WindowEvent.WINDOW_DEICONIFIED: l.windowDeiconified(e); break;
                case WindowEvent.WINDOW_ACTIVATED: l.windowActivated(e); break;
                case WindowEvent.WINDOW_DEACTIVATED: l.windowDeactivated(e); break;
                default:
            }
        }
    }

    static void processWindowFocusEvent(Window self, WindowEvent e) {
        Object[] all = self.windowFocusListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            WindowFocusListener l = (WindowFocusListener) all[i];
            if (e.getID() == WindowEvent.WINDOW_GAINED_FOCUS) l.windowGainedFocus(e);
            else l.windowLostFocus(e);
        }
    }

    static void processWindowStateEvent(Window self, WindowEvent e) {
        Object[] all = self.stateListeners;
        for (int i = 0; all != null && i < all.length; i++) ((WindowStateListener) all[i]).windowStateChanged(e);
    }

    static boolean isActive(Window self) {
        return false;
    }

    static boolean isFocused(Window self) {
        return false;
    }

    static Component getFocusOwner(Window self) {
        return null;
    }

    static Component getMostRecentFocusOwner(Window self) {
        return null;
    }

    static boolean getFocusableWindowState(Window self) {
        return !self.unfocusable;
    }

    static void setFocusableWindowState(Window self, boolean focusable) {
        self.unfocusable = !focusable;
    }

    static boolean isFocusableWindow(Window self) {
        return self.getFocusableWindowState();
    }

    static boolean isFocusCycleRoot(Window self) {
        return true;
    }

    /** A window always is the root of a cycle. */
    static void setFocusCycleRoot(Window self, boolean root) {}

    static Container getFocusCycleRootAncestor(Window self) {
        return null;
    }

    static GraphicsConfiguration getGraphicsConfiguration(Window self) {
        return GraphicsEnvironment.getLocalGraphicsEnvironment().getDefaultScreenDevice().getDefaultConfiguration();
    }

    static String getWarningString(Window self) {
        return null;
    }

    static void setLocationRelativeTo(Window self, Component c) {
        Rectangle area = c != null && c.isShowing() ? new Rectangle(c.getLocationOnScreen(), c.getSize())
            : self.getGraphicsConfiguration().getBounds();
        self.setLocation(area.x + (area.width - self.width) / 2, area.y + (area.height - self.height) / 2);
    }
}
