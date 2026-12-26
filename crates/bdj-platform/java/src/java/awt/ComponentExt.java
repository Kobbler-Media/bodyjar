package java.awt;

import java.awt.event.*;
import java.awt.image.ColorModel;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.util.EventListener;
import java.util.Locale;
import java.util.Set;

/** Members of Component. */
final class ComponentExt {
    private static final int FIRST_HAVI_EVENT = 2000;

    private ComponentExt() {}

    static Rectangle bounds(Component self) {
        return self.getBounds();
    }

    static Point location(Component self) {
        return self.getLocation();
    }

    static Point getLocation(Component self, Point out) {
        Point p = out == null ? new Point() : out;
        p.setLocation(self.x, self.y);
        return p;
    }

    static Point getLocationOnScreen(Component self) {
        if (!self.isShowing()) {
            throw new IllegalComponentStateException("component must be showing on the screen to determine its location");
        }
        Point p = new Point();
        for (Component c = self; c != null; c = c.parent) p.translate(c.x, c.y);
        return p;
    }

    static void move(Component self, int x, int y) {
        self.setLocation(x, y);
    }

    static void resize(Component self, int width, int height) {
        self.setSize(width, height);
    }

    static void resize(Component self, Dimension size) {
        self.setSize(size);
    }

    static void reshape(Component self, int x, int y, int width, int height) {
        self.setBounds(x, y, width, height);
    }

    static boolean inside(Component self, int x, int y) {
        return self.contains(x, y);
    }

    static Component locate(Component self, int x, int y) {
        return self.getComponentAt(x, y);
    }

    static Component getComponentAt(Component self, Point p) {
        return self.getComponentAt(p.x, p.y);
    }

    static void enable(Component self) {
        self.setEnabled(true);
    }

    static void enable(Component self, boolean on) {
        self.setEnabled(on);
    }

    static void disable(Component self) {
        self.setEnabled(false);
    }

    static void show(Component self, boolean on) {
        self.setVisible(on);
    }

    static void layout(Component self) {
        self.doLayout();
    }

    static Dimension getPreferredSize(Component self) {
        return self.preferredSize == null ? self.getMinimumSize() : new Dimension(self.preferredSize);
    }

    static Dimension getMinimumSize(Component self) {
        return self.minimumSize == null ? self.getSize() : new Dimension(self.minimumSize);
    }

    static Dimension getMaximumSize(Component self) {
        return self.maximumSize == null ? new Dimension(Short.MAX_VALUE, Short.MAX_VALUE) : new Dimension(self.maximumSize);
    }

    static Dimension preferredSize(Component self) {
        return self.getPreferredSize();
    }

    static Dimension minimumSize(Component self) {
        return self.getMinimumSize();
    }

    static void setPreferredSize(Component self, Dimension size) {
        self.preferredSize = size == null ? null : new Dimension(size);
    }

    static void setMinimumSize(Component self, Dimension size) {
        self.minimumSize = size == null ? null : new Dimension(size);
    }

    static void setMaximumSize(Component self, Dimension size) {
        self.maximumSize = size == null ? null : new Dimension(size);
    }

    static boolean isPreferredSizeSet(Component self) {
        return self.preferredSize != null;
    }

    static boolean isMinimumSizeSet(Component self) {
        return self.minimumSize != null;
    }

    static boolean isMaximumSizeSet(Component self) {
        return self.maximumSize != null;
    }

    static boolean isBackgroundSet(Component self) {
        return self.background != null;
    }

    static boolean isForegroundSet(Component self) {
        return self.foreground != null;
    }

    static boolean isFontSet(Component self) {
        return self.font != null;
    }

    static Cursor getCursor(Component self) {
        for (Component c = self; c != null; c = c.parent) {
            if (c.cursor != null) return c.cursor;
        }
        return Cursor.getDefaultCursor();
    }

    static boolean isValid(Component self) {
        return self.valid && self.isDisplayable();
    }

    static boolean isCursorSet(Component self) {
        return self.cursor != null;
    }

    static boolean getIgnoreRepaint(Component self) {
        return self.ignoreRepaint;
    }

    static void setIgnoreRepaint(Component self, boolean ignore) {
        self.ignoreRepaint = ignore;
    }

    static ColorModel getColorModel(Component self) {
        return self.getToolkit().getColorModel();
    }

    static GraphicsConfiguration getGraphicsConfiguration(Component self) {
        if (!self.isDisplayable()) return null;
        return GraphicsEnvironment.getLocalGraphicsEnvironment().getDefaultScreenDevice().getDefaultConfiguration();
    }

    static Locale getLocale(Component self) {
        for (Component c = self; c != null; c = c.parent) {
            if (c.locale != null) return c.locale;
        }
        return Locale.getDefault();
    }

    static void setLocale(Component self, Locale locale) {
        self.locale = locale;
        self.invalidate();
    }

    static String paramString(Component self) {
        return (self.getName() == null ? "" : self.getName()) + "," + self.x + "," + self.y + "," + self.width + "x"
            + self.height + (self.isValid() ? "" : ",invalid") + (self.visible ? "" : ",hidden")
            + (self.enabled ? "" : ",disabled");
    }

    static String toString(Component self) {
        return self.getClass().getName() + "[" + self.paramString() + "]";
    }

    static void list(Component self) {
        self.list(System.out, 0);
    }

    static void list(Component self, PrintStream out) {
        self.list(out, 0);
    }

    static void list(Component self, PrintStream out, int indent) {
        for (int i = 0; i < indent; i++) out.print(" ");
        out.println(self.toString());
    }

    static void list(Component self, PrintWriter out) {
        self.list(out, 0);
    }

    static void list(Component self, PrintWriter out, int indent) {
        for (int i = 0; i < indent; i++) out.print(" ");
        out.println(self.toString());
    }

    static boolean requestFocus(Component self, boolean temporary) {
        return self.requestFocusInWindow();
    }

    static boolean requestFocusInWindow(Component self, boolean temporary) {
        return self.requestFocusInWindow();
    }

    static void transferFocus(Component self) {
        Traversal.move(self, true);
    }

    static void nextFocus(Component self) {
        self.transferFocus();
    }

    static void transferFocusBackward(Component self) {
        Traversal.move(self, false);
    }

    static void transferFocusUpCycle(Component self) {
        Container root = self.getFocusCycleRootAncestor();
        if (root != null) Traversal.move(root, true);
    }

    static Container getFocusCycleRootAncestor(Component self) {
        for (Container c = self.parent; c != null; c = c.parent) {
            if (c.isFocusCycleRoot() || c.parent == null && c.isDisplayable()) return c;
        }
        return null;
    }

    static boolean isFocusCycleRoot(Component self, Container container) {
        return self.getFocusCycleRootAncestor() == container;
    }

    static boolean getFocusTraversalKeysEnabled(Component self) {
        return !self.traversalKeysOff;
    }

    static void setFocusTraversalKeysEnabled(Component self, boolean on) {
        self.traversalKeysOff = !on;
    }

    static void setFocusTraversalKeys(Component self, int id, Set keys) {
        Traversal.setKeys(self, id, keys, KeyboardFocusManager.UP_CYCLE_TRAVERSAL_KEYS);
    }

    static Set getFocusTraversalKeys(Component self, int id) {
        return Traversal.keys(self, id);
    }

    static boolean areFocusTraversalKeysSet(Component self, int id) {
        Traversal.check(id, KeyboardFocusManager.UP_CYCLE_TRAVERSAL_KEYS);
        return self.traversalKeys != null && self.traversalKeys[id] != null;
    }

    static void enableEvents(Component self, long mask) {
        self.eventMask |= mask;
        if ((mask & (AWTEvent.HIERARCHY_EVENT_MASK | AWTEvent.HIERARCHY_BOUNDS_EVENT_MASK)) != 0) Host.watchHierarchy();
    }

    static void disableEvents(Component self, long mask) {
        self.eventMask &= ~mask;
    }

    static void dispatchEvent(Component self, AWTEvent e) {
        EventWatchers.show(e);
        if (e instanceof KeyEvent && KeyboardFocusManager.getCurrentKeyboardFocusManager().dispatchEvent(e)) return;
        self.processEvent(e);
    }

    static void processEvent(Component self, AWTEvent e) {
        int id = e.getID();
        if (id >= FIRST_HAVI_EVENT) {
            self.processHaviEvent(e);
        } else if (e instanceof FocusEvent && id <= FocusEvent.FOCUS_LAST && id >= FocusEvent.FOCUS_FIRST) {
            self.processFocusEvent((FocusEvent) e);
        } else if (e instanceof MouseEvent) {
            if (id == MouseEvent.MOUSE_WHEEL) self.processMouseWheelEvent((MouseWheelEvent) e);
            else if (id == MouseEvent.MOUSE_MOVED || id == MouseEvent.MOUSE_DRAGGED) self.processMouseMotionEvent((MouseEvent) e);
            else self.processMouseEvent((MouseEvent) e);
        } else if (e instanceof KeyEvent) {
            self.processKeyEvent((KeyEvent) e);
        } else if (e instanceof HierarchyEvent) {
            if (id == HierarchyEvent.HIERARCHY_CHANGED) self.processHierarchyEvent((HierarchyEvent) e);
            else self.processHierarchyBoundsEvent((HierarchyEvent) e);
        } else if (e instanceof ComponentEvent && id >= ComponentEvent.COMPONENT_FIRST && id <= ComponentEvent.COMPONENT_LAST) {
            self.processComponentEvent((ComponentEvent) e);
        } else {
            self.processHaviEvent(e);
        }
    }

    static ComponentListener[] getComponentListeners(Component self) {
        return (ComponentListener[]) ListenerArrays.of(self.componentListeners, ComponentListener.class);
    }

    static void processComponentEvent(Component self, ComponentEvent e) {
        Object[] all = self.componentListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            ComponentListener l = (ComponentListener) all[i];
            switch (e.getID()) {
                case ComponentEvent.COMPONENT_RESIZED: l.componentResized(e); break;
                case ComponentEvent.COMPONENT_MOVED: l.componentMoved(e); break;
                case ComponentEvent.COMPONENT_SHOWN: l.componentShown(e); break;
                case ComponentEvent.COMPONENT_HIDDEN: l.componentHidden(e); break;
                default:
            }
        }
    }

    static FocusListener[] getFocusListeners(Component self) {
        return (FocusListener[]) ListenerArrays.of(self.focusListeners, FocusListener.class);
    }

    static void processFocusEvent(Component self, FocusEvent e) {
        Object[] all = self.focusListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            FocusListener l = (FocusListener) all[i];
            switch (e.getID()) {
                case FocusEvent.FOCUS_GAINED: l.focusGained(e); break;
                case FocusEvent.FOCUS_LOST: l.focusLost(e); break;
                default:
            }
        }
    }

    static HierarchyBoundsListener[] getHierarchyBoundsListeners(Component self) {
        return (HierarchyBoundsListener[]) ListenerArrays.of(self.boundsListeners, HierarchyBoundsListener.class);
    }

    static void processHierarchyBoundsEvent(Component self, HierarchyEvent e) {
        Object[] all = self.boundsListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            HierarchyBoundsListener l = (HierarchyBoundsListener) all[i];
            switch (e.getID()) {
                case HierarchyEvent.ANCESTOR_MOVED: l.ancestorMoved(e); break;
                case HierarchyEvent.ANCESTOR_RESIZED: l.ancestorResized(e); break;
                default:
            }
        }
    }

    static HierarchyListener[] getHierarchyListeners(Component self) {
        return (HierarchyListener[]) ListenerArrays.of(self.hierarchyListeners, HierarchyListener.class);
    }

    static void processHierarchyEvent(Component self, HierarchyEvent e) {
        Object[] all = self.hierarchyListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            ((HierarchyListener) all[i]).hierarchyChanged(e);
        }
    }

    static KeyListener[] getKeyListeners(Component self) {
        return (KeyListener[]) ListenerArrays.of(self.keyListeners, KeyListener.class);
    }

    static void processKeyEvent(Component self, KeyEvent e) {
        Object[] all = self.keyListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            KeyListener l = (KeyListener) all[i];
            switch (e.getID()) {
                case KeyEvent.KEY_TYPED: l.keyTyped(e); break;
                case KeyEvent.KEY_PRESSED: l.keyPressed(e); break;
                case KeyEvent.KEY_RELEASED: l.keyReleased(e); break;
                default:
            }
        }
    }

    static MouseListener[] getMouseListeners(Component self) {
        return (MouseListener[]) ListenerArrays.of(self.mouseListeners, MouseListener.class);
    }

    static void processMouseEvent(Component self, MouseEvent e) {
        Object[] all = self.mouseListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            MouseListener l = (MouseListener) all[i];
            switch (e.getID()) {
                case MouseEvent.MOUSE_CLICKED: l.mouseClicked(e); break;
                case MouseEvent.MOUSE_PRESSED: l.mousePressed(e); break;
                case MouseEvent.MOUSE_RELEASED: l.mouseReleased(e); break;
                case MouseEvent.MOUSE_ENTERED: l.mouseEntered(e); break;
                case MouseEvent.MOUSE_EXITED: l.mouseExited(e); break;
                default:
            }
        }
    }

    static MouseMotionListener[] getMouseMotionListeners(Component self) {
        return (MouseMotionListener[]) ListenerArrays.of(self.motionListeners, MouseMotionListener.class);
    }

    static void processMouseMotionEvent(Component self, MouseEvent e) {
        Object[] all = self.motionListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            MouseMotionListener l = (MouseMotionListener) all[i];
            switch (e.getID()) {
                case MouseEvent.MOUSE_DRAGGED: l.mouseDragged(e); break;
                case MouseEvent.MOUSE_MOVED: l.mouseMoved(e); break;
                default:
            }
        }
    }

    static MouseWheelListener[] getMouseWheelListeners(Component self) {
        return (MouseWheelListener[]) ListenerArrays.of(self.wheelListeners, MouseWheelListener.class);
    }

    static void processMouseWheelEvent(Component self, MouseWheelEvent e) {
        Object[] all = self.wheelListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            ((MouseWheelListener) all[i]).mouseWheelMoved(e);
        }
    }

    static EventListener[] getListeners(Component self, Class type) {
        return ListenerArrays.of(listeners(self, type), type);
    }

    private static Object[] listeners(Component self, Class type) {
        if (type == ComponentListener.class) return self.componentListeners;
        if (type == FocusListener.class) return self.focusListeners;
        if (type == HierarchyBoundsListener.class) return self.boundsListeners;
        if (type == HierarchyListener.class) return self.hierarchyListeners;
        if (type == KeyListener.class) return self.keyListeners;
        if (type == MouseListener.class) return self.mouseListeners;
        if (type == MouseMotionListener.class) return self.motionListeners;
        if (type == MouseWheelListener.class) return self.wheelListeners;
        return null;
    }
}
