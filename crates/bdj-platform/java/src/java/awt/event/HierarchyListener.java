package java.awt.event;

import java.util.EventListener;

/** Receives HierarchyEvents. */
public interface HierarchyListener extends EventListener {
    void hierarchyChanged(HierarchyEvent e);
}
