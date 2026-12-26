package java.awt.event;

import java.awt.AWTEvent;
import java.awt.Adjustable;

/** The value of an adjustable object changed. */
public class AdjustmentEvent extends AWTEvent {
    public static final int ADJUSTMENT_FIRST = 601;
    public static final int ADJUSTMENT_LAST = 601;
    public static final int ADJUSTMENT_VALUE_CHANGED = ADJUSTMENT_FIRST;
    public static final int UNIT_INCREMENT = 1;
    public static final int UNIT_DECREMENT = 2;
    public static final int BLOCK_DECREMENT = 3;
    public static final int BLOCK_INCREMENT = 4;
    public static final int TRACK = 5;

    private final int type;
    private final int value;
    private final boolean adjusting;

    public AdjustmentEvent(Adjustable source, int id, int type, int value) {
        this(source, id, type, value, false);
    }

    public AdjustmentEvent(Adjustable source, int id, int type, int value, boolean adjusting) {
        super(source, id);
        this.type = type;
        this.value = value;
        this.adjusting = adjusting;
    }

    public Adjustable getAdjustable() {
        return (Adjustable) getSource();
    }

    public int getValue() {
        return value;
    }

    public int getAdjustmentType() {
        return type;
    }

    public boolean getValueIsAdjusting() {
        return adjusting;
    }

    public String paramString() {
        return (getID() == ADJUSTMENT_VALUE_CHANGED ? "ADJUSTMENT_VALUE_CHANGED" : "unknown type")
            + ",adjType=" + typeName() + ",value=" + value + ",isAdjusting=" + adjusting;
    }

    private String typeName() {
        switch (type) {
            case UNIT_INCREMENT: return "UNIT_INCREMENT";
            case UNIT_DECREMENT: return "UNIT_DECREMENT";
            case BLOCK_INCREMENT: return "BLOCK_INCREMENT";
            case BLOCK_DECREMENT: return "BLOCK_DECREMENT";
            case TRACK: return "TRACK";
            default: return "unknown type";
        }
    }
}
