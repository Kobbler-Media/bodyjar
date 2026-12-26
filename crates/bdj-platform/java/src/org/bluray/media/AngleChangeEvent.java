package org.bluray.media;

import java.util.EventObject;

public class AngleChangeEvent extends EventObject {
    private final int angle;

    public AngleChangeEvent(AngleControl source, int angle) {
        super(source);
        this.angle = angle;
    }

    public int getAngle() {
        return angle;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",angle=" + angle + "]";
    }
}
