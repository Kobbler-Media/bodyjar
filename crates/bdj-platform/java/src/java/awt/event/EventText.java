package java.awt.event;

/** What the events with little state say about themselves, and when an action happened. */
final class EventText {
    private EventText() {}

    static long getWhen(ActionEvent self) {
        return self.when;
    }

    static String paramString(ActionEvent self) {
        return (self.getID() == ActionEvent.ACTION_PERFORMED ? "ACTION_PERFORMED" : "unknown type")
            + ",cmd=" + self.getActionCommand() + ",when=" + self.when
            + ",modifiers=" + KeyNames.getKeyModifiersText(self.getModifiers());
    }

    static String paramString(ItemEvent self) {
        String state = self.getStateChange() == ItemEvent.SELECTED ? "SELECTED"
            : self.getStateChange() == ItemEvent.DESELECTED ? "DESELECTED" : "unknown type";
        return (self.getID() == ItemEvent.ITEM_STATE_CHANGED ? "ITEM_STATE_CHANGED" : "unknown type")
            + ",item=" + self.getItem() + ",stateChange=" + state;
    }

    static String paramString(ComponentEvent self) {
        java.awt.Rectangle b = self.getComponent() == null ? null : self.getComponent().getBounds();
        String area = b == null ? " (null)" : " (" + b.x + "," + b.y + " " + b.width + "x" + b.height + ")";
        switch (self.getID()) {
            case ComponentEvent.COMPONENT_SHOWN: return "COMPONENT_SHOWN";
            case ComponentEvent.COMPONENT_HIDDEN: return "COMPONENT_HIDDEN";
            case ComponentEvent.COMPONENT_MOVED: return "COMPONENT_MOVED" + area;
            case ComponentEvent.COMPONENT_RESIZED: return "COMPONENT_RESIZED" + area;
            default: return "unknown type";
        }
    }

    static String paramString(ContainerEvent self) {
        String id = self.getID() == ContainerEvent.COMPONENT_ADDED ? "COMPONENT_ADDED"
            : self.getID() == ContainerEvent.COMPONENT_REMOVED ? "COMPONENT_REMOVED" : "unknown type";
        return id + ",child=" + self.getChild().getName();
    }

    static String paramString(FocusEvent self) {
        String id = self.getID() == FocusEvent.FOCUS_GAINED ? "FOCUS_GAINED"
            : self.getID() == FocusEvent.FOCUS_LOST ? "FOCUS_LOST" : "unknown type";
        return id + (self.isTemporary() ? ",temporary" : ",permanent") + ",opposite=" + self.getOppositeComponent();
    }

    static String paramString(PaintEvent self) {
        String id = self.getID() == PaintEvent.PAINT ? "PAINT"
            : self.getID() == PaintEvent.UPDATE ? "UPDATE" : "unknown type";
        return id + ",updateRect=" + self.getUpdateRect();
    }

    static String paramString(WindowEvent self) {
        return id(self) + ",opposite=" + self.getOppositeWindow() + ",oldState=" + state(self.getOldState())
            + ",newState=" + state(self.getNewState());
    }

    private static String id(WindowEvent e) {
        switch (e.getID()) {
            case WindowEvent.WINDOW_OPENED: return "WINDOW_OPENED";
            case WindowEvent.WINDOW_CLOSING: return "WINDOW_CLOSING";
            case WindowEvent.WINDOW_CLOSED: return "WINDOW_CLOSED";
            case WindowEvent.WINDOW_ICONIFIED: return "WINDOW_ICONIFIED";
            case WindowEvent.WINDOW_DEICONIFIED: return "WINDOW_DEICONIFIED";
            case WindowEvent.WINDOW_ACTIVATED: return "WINDOW_ACTIVATED";
            case WindowEvent.WINDOW_DEACTIVATED: return "WINDOW_DEACTIVATED";
            case WindowEvent.WINDOW_GAINED_FOCUS: return "WINDOW_GAINED_FOCUS";
            case WindowEvent.WINDOW_LOST_FOCUS: return "WINDOW_LOST_FOCUS";
            case WindowEvent.WINDOW_STATE_CHANGED: return "WINDOW_STATE_CHANGED";
            default: return "unknown type";
        }
    }

    private static String state(int state) {
        if (state == java.awt.Frame.NORMAL) return "NORMAL";
        String out = (state & java.awt.Frame.ICONIFIED) != 0 ? "ICONIFIED" : "";
        int max = state & java.awt.Frame.MAXIMIZED_BOTH;
        if (max == 0) return out;
        if (out.length() > 0) out += "+";
        return out + (max == java.awt.Frame.MAXIMIZED_BOTH ? "MAXIMIZED_BOTH"
            : max == java.awt.Frame.MAXIMIZED_HORIZ ? "MAXIMIZED_HORIZ" : "MAXIMIZED_VERT");
    }
}
