package org.dvb.media;

import javax.media.Controller;
import javax.media.ControllerEvent;
import javax.media.MediaLocator;

public class PresentationChangedEvent extends ControllerEvent {
    public static final int STREAM_UNAVAILABLE = 0;
    public static final int CA_FAILURE = 1;
    public static final int CA_RETURNED = 2;

    private final MediaLocator stream;
    private final int reason;

    public PresentationChangedEvent(Controller source, MediaLocator stream, int reason) {
        super(source);
        this.stream = stream;
        this.reason = reason;
    }

    public MediaLocator getStream() {
        return stream;
    }

    public int getReason() {
        return reason;
    }

    public String toString() {
        return getClass().getName() + "[source=" + source + ",stream=" + stream + ",reason=" + reason + "]";
    }
}
