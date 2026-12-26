package java.awt;

import java.awt.event.KeyEvent;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.Iterator;
import java.util.Set;

/** Moves the focus through a cycle of components, and the keys that do so. */
final class Traversal {
    private Traversal() {}

    /** Focuses the component after or before one in its cycle. */
    static void move(Component from, boolean forward) {
        Container root = from.getFocusCycleRootAncestor();
        for (Container c = from.parent; root == null && c != null; c = c.parent) {
            if (c.parent == null) root = c;
        }
        if (root == null) return;
        ArrayList stops = new ArrayList();
        collect(root, from, stops);
        int at = stops.indexOf(from), n = stops.size();
        for (int i = 1; i < n; i++) {
            Component c = (Component) stops.get((at + (forward ? i : n - i)) % n);
            if (accepts(c)) {
                c.requestFocus();
                return;
            }
        }
    }

    /** Focuses the first component inside a container. */
    static void enter(Container root) {
        ArrayList stops = new ArrayList();
        collect(root, null, stops);
        for (int i = 0; i < stops.size(); i++) {
            Component c = (Component) stops.get(i);
            if (accepts(c)) {
                c.requestFocus();
                return;
            }
        }
    }

    private static boolean accepts(Component c) {
        return c.enabled && c.isFocusTraversable() && !hasChildren(c);
    }

    private static boolean hasChildren(Component c) {
        return c instanceof Container && ((Container) c).getComponentCount() > 0;
    }

    /** Every visible component of a cycle that could take the focus, and the one it leaves. */
    private static void collect(Container parent, Component from, ArrayList out) {
        for (int i = 0; i < parent.getComponentCount(); i++) {
            Component c = parent.getComponent(i);
            if (c == from) out.add(c);
            if (!c.visible) continue;
            if (hasChildren(c)) {
                if (!((Container) c).isFocusCycleRoot()) collect((Container) c, from, out);
            } else if (c != from) {
                out.add(c);
            }
        }
    }

    static void check(int id, int last) {
        if (id < 0 || id > last) throw new IllegalArgumentException("invalid focus traversal key identifier");
    }

    static Set keys(Component self, int id) {
        check(id, KeyboardFocusManager.DOWN_CYCLE_TRAVERSAL_KEYS);
        for (Component c = self; c != null; c = c.parent) {
            if (c.traversalKeys != null && c.traversalKeys[id] != null) return (Set) c.traversalKeys[id];
        }
        return KeyboardFocusManager.getCurrentKeyboardFocusManager().getDefaultFocusTraversalKeys(id);
    }

    static void setKeys(Component self, int id, Set keys, int last) {
        check(id, last);
        Object[] all = new Object[KeyboardFocusManager.DOWN_CYCLE_TRAVERSAL_KEYS + 1];
        for (int i = 0; self.traversalKeys != null && i < all.length; i++) all[i] = self.traversalKeys[i];
        all[id] = keys == null ? null : checked(keys, id, all);
        self.traversalKeys = all;
    }

    /** An unmodifiable copy of a set of key strokes, none of which means another direction. */
    static Set checked(Set keys, int id, Object[] others) {
        for (Iterator i = keys.iterator(); i.hasNext();) {
            Object key = i.next();
            if (!(key instanceof AWTKeyStroke)) throw new IllegalArgumentException("cannot set null focus traversal key");
            if (((AWTKeyStroke) key).getKeyEventType() == KeyEvent.KEY_TYPED) {
                throw new IllegalArgumentException("focus traversal keys cannot map to KEY_TYPED events");
            }
            for (int j = 0; j < others.length; j++) {
                if (j != id && others[j] != null && ((Set) others[j]).contains(key)) {
                    throw new IllegalArgumentException("focus traversal keys must be unique for a Component");
                }
            }
        }
        return Collections.unmodifiableSet(new HashSet(keys));
    }
}
