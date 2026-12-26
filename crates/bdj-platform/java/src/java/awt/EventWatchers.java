package java.awt;

import java.awt.event.*;

/** The listeners an application's toolkit shows every event to. */
final class EventWatchers {
    private Object[] listeners = {};
    private long[] masks = {};

    static void add(AWTEventListener l, long mask) {
        if (l == null) return;
        EventQueue queue = EventQueue.system();
        synchronized (queue) {
            EventWatchers old = queue.watchers, next = new EventWatchers();
            int n = old == null ? 0 : old.listeners.length;
            next.listeners = new Object[n + 1];
            next.masks = new long[n + 1];
            for (int i = 0; i < n; i++) {
                next.listeners[i] = old.listeners[i];
                next.masks[i] = old.masks[i];
            }
            next.listeners[n] = l;
            next.masks[n] = mask;
            queue.watchers = next;
        }
    }

    static void remove(AWTEventListener l) {
        EventQueue queue = EventQueue.system();
        synchronized (queue) {
            EventWatchers old = queue.watchers;
            queue.watchers = null;
            for (int i = 0; old != null && i < old.listeners.length; i++) {
                if (old.listeners[i] != l) add((AWTEventListener) old.listeners[i], old.masks[i]);
            }
        }
    }

    static void show(AWTEvent e) {
        EventWatchers all = EventQueue.system().watchers;
        if (all == null) return;
        long mask = mask(e);
        for (int i = 0; i < all.listeners.length; i++) {
            if ((all.masks[i] & mask) != 0) ((AWTEventListener) all.listeners[i]).eventDispatched(e);
        }
    }

    private static long mask(AWTEvent e) {
        int id = e.getID();
        switch (id) {
            case MouseEvent.MOUSE_MOVED:
            case MouseEvent.MOUSE_DRAGGED: return AWTEvent.MOUSE_MOTION_EVENT_MASK;
            case MouseEvent.MOUSE_WHEEL: return AWTEvent.MOUSE_WHEEL_EVENT_MASK;
            case WindowEvent.WINDOW_GAINED_FOCUS:
            case WindowEvent.WINDOW_LOST_FOCUS: return AWTEvent.WINDOW_FOCUS_EVENT_MASK;
            case WindowEvent.WINDOW_STATE_CHANGED: return AWTEvent.WINDOW_STATE_EVENT_MASK;
            case HierarchyEvent.ANCESTOR_MOVED:
            case HierarchyEvent.ANCESTOR_RESIZED: return AWTEvent.HIERARCHY_BOUNDS_EVENT_MASK;
            default:
        }
        switch (id / 100) {
            case 1: return AWTEvent.COMPONENT_EVENT_MASK;
            case 2: return AWTEvent.WINDOW_EVENT_MASK;
            case 3: return AWTEvent.CONTAINER_EVENT_MASK;
            case 4: return AWTEvent.KEY_EVENT_MASK;
            case 5: return AWTEvent.MOUSE_EVENT_MASK;
            case 6: return AWTEvent.ADJUSTMENT_EVENT_MASK;
            case 7: return AWTEvent.ITEM_EVENT_MASK;
            case 8: return AWTEvent.PAINT_EVENT_MASK;
            case 9: return AWTEvent.TEXT_EVENT_MASK;
            case 10: return e instanceof ActionEvent ? AWTEvent.ACTION_EVENT_MASK : AWTEvent.FOCUS_EVENT_MASK;
            case 12: return AWTEvent.INVOCATION_EVENT_MASK;
            case 14: return AWTEvent.HIERARCHY_EVENT_MASK;
            default: return 0;
        }
    }
}
