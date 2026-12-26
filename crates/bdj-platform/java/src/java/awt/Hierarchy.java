package java.awt;

import java.awt.event.HierarchyEvent;

/** Tells components about changes to themselves or above them. */
final class Hierarchy {
    private Hierarchy() {}

    /** The change is a set of HierarchyEvent's flags, or the id of an ancestor event. */
    static void changed(Component changed, Container parent, int change) {
        if (change < HierarchyEvent.HIERARCHY_FIRST) tell(changed, changed, parent, change);
        else tellBelow(changed, changed, parent, change);
    }

    private static void tell(Component c, Component changed, Container parent, int change) {
        boolean bounds = change >= HierarchyEvent.HIERARCHY_FIRST;
        int seen = change;
        if (!bounds && !c.visible) seen &= ~HierarchyEvent.SHOWING_CHANGED;
        if (seen == 0) return;
        Object[] listeners = bounds ? c.boundsListeners : c.hierarchyListeners;
        long mask = bounds ? AWTEvent.HIERARCHY_BOUNDS_EVENT_MASK : AWTEvent.HIERARCHY_EVENT_MASK;
        if (listeners != null && listeners.length > 0 || (c.eventMask & mask) != 0) {
            c.dispatchEvent(bounds ? new HierarchyEvent(c, change, changed, parent)
                : new HierarchyEvent(c, HierarchyEvent.HIERARCHY_CHANGED, changed, parent, seen));
        }
        tellBelow(c, changed, parent, seen);
    }

    private static void tellBelow(Component c, Component changed, Container parent, int change) {
        if (!(c instanceof Container)) return;
        Object[] children = ((Container) c).children;
        for (int i = 0; children != null && i < children.length; i++) {
            tell((Component) children[i], changed, parent, change);
        }
    }
}
