package org.bluray.media;

import java.util.EventObject;

public class PiPStatusEvent extends EventObject {
    private final boolean available;

    public PiPStatusEvent(boolean available, PiPControl source) {
        super(source);
        this.available = available;
    }

    public boolean isPiPAvailable() {
        return available;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",available=" + available + "]";
    }
}
