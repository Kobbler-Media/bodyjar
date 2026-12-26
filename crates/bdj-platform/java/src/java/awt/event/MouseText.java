package java.awt.event;

import java.awt.Point;

/** Members of MouseEvent that locate and describe it. */
final class MouseText {
    private MouseText() {}

    static Point getLocationOnScreen(MouseEvent self) {
        return new Point(self.getXOnScreen(), self.getYOnScreen());
    }

    static String getMouseModifiersText(int modifiers) {
        return Modifiers.text(modifiers, new int[] {
            InputEvent.ALT_MASK, InputEvent.META_MASK, InputEvent.CTRL_MASK, InputEvent.SHIFT_MASK,
            InputEvent.ALT_GRAPH_MASK, InputEvent.BUTTON1_MASK | InputEvent.BUTTON1_DOWN_MASK,
            InputEvent.BUTTON2_MASK | InputEvent.BUTTON2_DOWN_MASK, InputEvent.BUTTON3_MASK | InputEvent.BUTTON3_DOWN_MASK,
        }, "Alt|Meta|Ctrl|Shift|Alt Graph|Button1|Button2|Button3");
    }

    static String paramString(MouseEvent self) {
        String out = id(self.getID()) + ",(" + self.getX() + "," + self.getY() + "),absolute(" + self.getXOnScreen()
            + "," + self.getYOnScreen() + "),button=" + self.getButton();
        if (self.getModifiers() != 0) out += ",modifiers=" + getMouseModifiersText(self.getModifiers());
        int extended = self.getModifiersEx();
        if (extended != 0) out += ",extModifiers=" + Modifiers.getModifiersExText(extended);
        return out + ",clickCount=" + self.getClickCount();
    }

    private static String id(int id) {
        switch (id) {
            case MouseEvent.MOUSE_PRESSED: return "MOUSE_PRESSED";
            case MouseEvent.MOUSE_RELEASED: return "MOUSE_RELEASED";
            case MouseEvent.MOUSE_CLICKED: return "MOUSE_CLICKED";
            case MouseEvent.MOUSE_ENTERED: return "MOUSE_ENTERED";
            case MouseEvent.MOUSE_EXITED: return "MOUSE_EXITED";
            case MouseEvent.MOUSE_MOVED: return "MOUSE_MOVED";
            case MouseEvent.MOUSE_DRAGGED: return "MOUSE_DRAGGED";
            case MouseEvent.MOUSE_WHEEL: return "MOUSE_WHEEL";
            default: return "unknown type";
        }
    }
}
