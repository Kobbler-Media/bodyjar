package java.awt;

import java.awt.event.ContainerEvent;
import java.awt.event.ContainerListener;
import java.awt.event.HierarchyEvent;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.util.EventListener;
import java.util.Set;

/** Members of Container. */
final class ContainerExt {
    private ContainerExt() {}

    static Component add(Container self, Component comp) {
        self.addImpl(comp, null, -1);
        return comp;
    }

    static Component add(Container self, Component comp, int index) {
        self.addImpl(comp, null, index);
        return comp;
    }

    static Component add(Container self, String name, Component comp) {
        self.addImpl(comp, name, -1);
        return comp;
    }

    static void add(Container self, Component comp, Object constraints) {
        self.addImpl(comp, constraints, -1);
    }

    static void add(Container self, Component comp, Object constraints, int index) {
        self.addImpl(comp, constraints, index);
    }

    static void addImpl(Container self, Component comp, Object constraints, int index) {
        if (comp == null) throw new NullPointerException();
        if (comp instanceof Window) throw new IllegalArgumentException("adding a window to a container");
        for (Container c = self; c != null; c = c.parent) {
            if (c == comp) throw new IllegalArgumentException("adding container's parent to itself");
        }
        checkPosition(self, index);
        if (comp.parent != null) {
            comp.parent.remove(comp);
            checkPosition(self, index);
        }
        self.insertChild(comp, index);
        self.invalidate();
        comp.addNotify();
        LayoutManager layout = self.layoutMgr;
        if (layout instanceof LayoutManager2) ((LayoutManager2) layout).addLayoutComponent(comp, constraints);
        else if (layout != null && constraints instanceof String) layout.addLayoutComponent((String) constraints, comp);
        if (comp.visible) self.exposeChild(comp);
        changed(self, comp, ContainerEvent.COMPONENT_ADDED);
        comp.hierarchyChanged(self, change(comp, comp.isShowing()));
    }

    private static void checkPosition(Container self, int index) {
        if (index < -1 || index > self.getComponentCount()) throw new IllegalArgumentException("illegal component position");
    }

    private static int change(Component comp, boolean showing) {
        return HierarchyEvent.PARENT_CHANGED | (showing ? HierarchyEvent.SHOWING_CHANGED : 0)
            | (comp.isDisplayable() ? HierarchyEvent.DISPLAYABILITY_CHANGED : 0);
    }

    private static void changed(Container self, Component child, int id) {
        if (self.containerListeners != null && self.containerListeners.length > 0
                || (self.eventMask & AWTEvent.CONTAINER_EVENT_MASK) != 0) {
            self.dispatchEvent(new ContainerEvent(self, id, child));
        }
    }

    static void remove(Container self, Component comp) {
        int index = comp == null ? -1 : self.getComponentZOrder(comp);
        if (index >= 0) self.remove(index);
    }

    static void remove(Container self, int index) {
        take(self, self.getComponent(index));
    }

    static void removeAll(Container self) {
        while (self.getComponentCount() > 0) take(self, self.getComponent(self.getComponentCount() - 1));
    }

    private static void take(Container self, Component comp) {
        int change = change(comp, comp.isShowing());
        comp.removeNotify();
        if (self.layoutMgr != null) self.layoutMgr.removeLayoutComponent(comp);
        self.takeChild(comp);
        self.invalidate();
        changed(self, comp, ContainerEvent.COMPONENT_REMOVED);
        comp.hierarchyChanged(self, change);
    }

    static int countComponents(Container self) {
        return self.getComponentCount();
    }

    static int getComponentZOrder(Container self, Component comp) {
        for (int i = 0; i < self.getComponentCount(); i++) {
            if (self.children[i] == comp) return i;
        }
        return -1;
    }

    static Component getComponentAt(Container self, Point p) {
        return self.getComponentAt(p.x, p.y);
    }

    static Component findComponentAt(Container self, Point p) {
        return self.findComponentAt(p.x, p.y);
    }

    static Component findComponentAt(Container self, int x, int y) {
        if (!self.visible || !self.contains(x, y)) return null;
        for (int i = 0; i < self.getComponentCount(); i++) {
            Component c = self.getComponent(i);
            if (!c.visible || !c.contains(x - c.x, y - c.y)) continue;
            if (!(c instanceof Container)) return c;
            Component deeper = ((Container) c).findComponentAt(x - c.x, y - c.y);
            if (deeper != null) return deeper;
        }
        return self;
    }

    static Insets getInsets(Container self) {
        return new Insets(0, 0, 0, 0);
    }

    static Insets insets(Container self) {
        return self.getInsets();
    }

    static void doLayout(Container self) {
        if (self.layoutMgr != null) self.layoutMgr.layoutContainer(self);
    }

    static void invalidate(Container self) {
        if (self.layoutMgr instanceof LayoutManager2) ((LayoutManager2) self.layoutMgr).invalidateLayout(self);
        self.markInvalid();
    }

    static void validate(Container self) {
        if (!self.valid) self.validateTree();
    }

    static void validateTree(Container self) {
        self.doLayout();
        Component[] all = self.getComponents();
        for (int i = 0; i < all.length; i++) all[i].validate();
        self.valid = true;
    }

    static Dimension getPreferredSize(Container self) {
        if (self.preferredSize != null) return new Dimension(self.preferredSize);
        return self.layoutMgr == null ? self.getSize() : self.layoutMgr.preferredLayoutSize(self);
    }

    static Dimension getMinimumSize(Container self) {
        if (self.minimumSize != null) return new Dimension(self.minimumSize);
        return self.layoutMgr == null ? self.getSize() : self.layoutMgr.minimumLayoutSize(self);
    }

    static Dimension getMaximumSize(Container self) {
        if (self.maximumSize == null && self.layoutMgr instanceof LayoutManager2) {
            return ((LayoutManager2) self.layoutMgr).maximumLayoutSize(self);
        }
        return ComponentExt.getMaximumSize(self);
    }

    static float getAlignmentX(Container self) {
        return self.layoutMgr instanceof LayoutManager2 ? ((LayoutManager2) self.layoutMgr).getLayoutAlignmentX(self) : 0.5f;
    }

    static float getAlignmentY(Container self) {
        return self.layoutMgr instanceof LayoutManager2 ? ((LayoutManager2) self.layoutMgr).getLayoutAlignmentY(self) : 0.5f;
    }

    static boolean isFocusCycleRoot(Container self) {
        return self.focusCycleRoot;
    }

    static boolean isFocusCycleRoot(Container self, Container container) {
        return self == container && self.isFocusCycleRoot() || ComponentExt.isFocusCycleRoot(self, container);
    }

    static void setFocusCycleRoot(Container self, boolean root) {
        self.focusCycleRoot = root;
    }

    static void transferFocusDownCycle(Container self) {
        if (self.isFocusCycleRoot()) Traversal.enter(self);
    }

    static void setFocusTraversalKeys(Container self, int id, Set keys) {
        Traversal.setKeys(self, id, keys, KeyboardFocusManager.DOWN_CYCLE_TRAVERSAL_KEYS);
    }

    static boolean areFocusTraversalKeysSet(Container self, int id) {
        Traversal.check(id, KeyboardFocusManager.DOWN_CYCLE_TRAVERSAL_KEYS);
        return self.traversalKeys != null && self.traversalKeys[id] != null;
    }

    static void list(Container self, PrintStream out, int indent) {
        ComponentExt.list(self, out, indent);
        for (int i = 0; i < self.getComponentCount(); i++) self.getComponent(i).list(out, indent + 1);
    }

    static void list(Container self, PrintWriter out, int indent) {
        ComponentExt.list(self, out, indent);
        for (int i = 0; i < self.getComponentCount(); i++) self.getComponent(i).list(out, indent + 1);
    }

    static String paramString(Container self) {
        String layout = self.layoutMgr == null ? "" : ",layout=" + self.layoutMgr.getClass().getName();
        return ComponentExt.paramString(self) + layout;
    }

    static ContainerListener[] getContainerListeners(Container self) {
        return (ContainerListener[]) ListenerArrays.of(self.containerListeners, ContainerListener.class);
    }

    static EventListener[] getListeners(Container self, Class type) {
        return type == ContainerListener.class ? self.getContainerListeners() : ComponentExt.getListeners(self, type);
    }

    static void processEvent(Container self, AWTEvent e) {
        if (e instanceof ContainerEvent) self.processContainerEvent((ContainerEvent) e);
        else ComponentExt.processEvent(self, e);
    }

    static void processContainerEvent(Container self, ContainerEvent e) {
        Object[] all = self.containerListeners;
        for (int i = 0; all != null && i < all.length; i++) {
            ContainerListener l = (ContainerListener) all[i];
            if (e.getID() == ContainerEvent.COMPONENT_ADDED) l.componentAdded(e);
            else if (e.getID() == ContainerEvent.COMPONENT_REMOVED) l.componentRemoved(e);
        }
    }
}
