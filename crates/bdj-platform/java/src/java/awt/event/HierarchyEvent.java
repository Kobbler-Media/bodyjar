package java.awt.event;

import java.awt.AWTEvent;
import java.awt.Component;
import java.awt.Container;

/** An ancestor of a component, or the component itself, was moved, resized, shown, hidden or put elsewhere. */
public class HierarchyEvent extends AWTEvent {
    public static final int HIERARCHY_FIRST = 1400;
    public static final int HIERARCHY_CHANGED = HIERARCHY_FIRST;
    public static final int ANCESTOR_MOVED = 1401;
    public static final int ANCESTOR_RESIZED = 1402;
    public static final int HIERARCHY_LAST = ANCESTOR_RESIZED;
    public static final int PARENT_CHANGED = 1;
    public static final int DISPLAYABILITY_CHANGED = 2;
    public static final int SHOWING_CHANGED = 4;

    private final Component changed;
    private final Container changedParent;
    private final long changeFlags;

    public HierarchyEvent(Component source, int id, Component changed, Container changedParent) {
        this(source, id, changed, changedParent, 0);
    }

    public HierarchyEvent(Component source, int id, Component changed, Container changedParent, long changeFlags) {
        super(source, id);
        this.changed = changed;
        this.changedParent = changedParent;
        this.changeFlags = changeFlags;
    }

    public Component getComponent() {
        Object source = getSource();
        return source instanceof Component ? (Component) source : null;
    }

    public Component getChanged() {
        return changed;
    }

    public Container getChangedParent() {
        return changedParent;
    }

    public long getChangeFlags() {
        return changeFlags;
    }

    public String paramString() {
        String id;
        switch (getID()) {
            case ANCESTOR_MOVED: id = "ANCESTOR_MOVED"; break;
            case ANCESTOR_RESIZED: id = "ANCESTOR_RESIZED"; break;
            case HIERARCHY_CHANGED: return "HIERARCHY_CHANGED (" + flags() + changed + "," + changedParent + ")";
            default: return "unknown type";
        }
        return id + " (" + changed + "," + changedParent + ")";
    }

    private String flags() {
        long known = PARENT_CHANGED | DISPLAYABILITY_CHANGED | SHOWING_CHANGED;
        return ((changeFlags & PARENT_CHANGED) != 0 ? "PARENT_CHANGED," : "")
            + ((changeFlags & DISPLAYABILITY_CHANGED) != 0 ? "DISPLAYABILITY_CHANGED," : "")
            + ((changeFlags & SHOWING_CHANGED) != 0 ? "SHOWING_CHANGED," : "")
            + ((changeFlags & ~known) != 0 ? "0x" + Long.toHexString(changeFlags & ~known) + "," : "");
    }
}
