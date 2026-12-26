package java.awt.event;

import java.awt.Component;

/** The wheel of a pointing device turned. */
public class MouseWheelEvent extends MouseEvent {
    public static final int WHEEL_UNIT_SCROLL = 0;
    public static final int WHEEL_BLOCK_SCROLL = 1;

    private final int scrollType;
    private final int scrollAmount;
    private final int wheelRotation;

    public MouseWheelEvent(Component source, int id, long when, int modifiers, int x, int y, int clickCount,
            boolean popupTrigger, int scrollType, int scrollAmount, int wheelRotation) {
        super(source, id, when, modifiers, x, y, clickCount, popupTrigger);
        this.scrollType = scrollType;
        this.scrollAmount = scrollAmount;
        this.wheelRotation = wheelRotation;
    }

    public MouseWheelEvent(Component source, int id, long when, int modifiers, int x, int y, int xAbs, int yAbs,
            int clickCount, boolean popupTrigger, int scrollType, int scrollAmount, int wheelRotation) {
        super(source, id, when, modifiers, x, y, xAbs, yAbs, clickCount, popupTrigger, NOBUTTON);
        this.scrollType = scrollType;
        this.scrollAmount = scrollAmount;
        this.wheelRotation = wheelRotation;
    }

    public int getScrollType() {
        return scrollType;
    }

    public int getScrollAmount() {
        return scrollAmount;
    }

    public int getWheelRotation() {
        return wheelRotation;
    }

    public int getUnitsToScroll() {
        return scrollAmount * wheelRotation;
    }

    public String paramString() {
        String type = scrollType == WHEEL_UNIT_SCROLL ? "WHEEL_UNIT_SCROLL"
            : scrollType == WHEEL_BLOCK_SCROLL ? "WHEEL_BLOCK_SCROLL" : "unknown scroll type";
        return super.paramString() + ",scrollType=" + type + ",scrollAmount=" + scrollAmount
            + ",wheelRotation=" + wheelRotation;
    }
}
