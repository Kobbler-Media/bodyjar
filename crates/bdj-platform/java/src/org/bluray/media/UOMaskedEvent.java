package org.bluray.media;

import java.util.EventObject;

public class UOMaskedEvent extends EventObject {
    private final int position;

    public UOMaskedEvent(UOMaskTableControl source, int position) {
        super(source);
        this.position = position;
    }

    public int getUOMaskPosition() {
        return position;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",position=" + position + "]";
    }
}
