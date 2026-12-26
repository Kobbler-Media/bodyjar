package org.dvb.media;

import javax.media.Controller;
import javax.media.MediaLocator;
import javax.media.StopEvent;

public class ServiceRemovedEvent extends StopEvent {
    private final MediaLocator stream;

    public ServiceRemovedEvent(Controller source) {
        this(source, 0, 0, 0, null);
    }

    public ServiceRemovedEvent(Controller source, int previous, int current, int target, MediaLocator stream) {
        super(source, previous, current, target, null);
        this.stream = stream;
    }

    public MediaLocator getStream() {
        return stream;
    }

    public String toString() {
        return getClass().getName() + "[source=" + source + ",stream=" + stream + "]";
    }
}
