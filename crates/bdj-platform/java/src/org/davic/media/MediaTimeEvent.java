package org.davic.media;

import java.util.EventObject;

public class MediaTimeEvent extends EventObject {
    private final long eventTime;
    private final int eventId;

    public MediaTimeEvent(Object source, long eventTime, int eventId) {
        super(source);
        this.eventTime = eventTime;
        this.eventId = eventId;
    }

    public long getEventTime() {
        return eventTime;
    }

    public int getEventId() {
        return eventId;
    }
}
