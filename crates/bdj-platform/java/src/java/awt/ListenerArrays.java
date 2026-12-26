package java.awt;

import java.awt.event.*;
import java.util.EventListener;

/** Arrays of a listener type, made without java.lang.reflect.Array. */
final class ListenerArrays {
    private ListenerArrays() {}

    /** The listeners, all of a type of java.awt.event, in an array of that type. */
    static EventListener[] of(Object[] listeners, Class type) {
        int n = listeners == null ? 0 : listeners.length;
        EventListener[] out = make(type, n);
        for (int i = 0; i < n; i++) out[i] = (EventListener) listeners[i];
        return out;
    }

    private static EventListener[] make(Class type, int n) {
        if (type == ActionListener.class) return new ActionListener[n];
        if (type == AdjustmentListener.class) return new AdjustmentListener[n];
        if (type == ComponentListener.class) return new ComponentListener[n];
        if (type == ContainerListener.class) return new ContainerListener[n];
        if (type == FocusListener.class) return new FocusListener[n];
        if (type == HierarchyBoundsListener.class) return new HierarchyBoundsListener[n];
        if (type == HierarchyListener.class) return new HierarchyListener[n];
        if (type == ItemListener.class) return new ItemListener[n];
        if (type == KeyListener.class) return new KeyListener[n];
        if (type == MouseListener.class) return new MouseListener[n];
        if (type == MouseMotionListener.class) return new MouseMotionListener[n];
        if (type == MouseWheelListener.class) return new MouseWheelListener[n];
        if (type == TextListener.class) return new TextListener[n];
        if (type == WindowFocusListener.class) return new WindowFocusListener[n];
        if (type == WindowListener.class) return new WindowListener[n];
        if (type == WindowStateListener.class) return new WindowStateListener[n];
        if (!EventListener.class.isAssignableFrom(type)) throw new ClassCastException(type.getName());
        return new EventListener[n];
    }
}
