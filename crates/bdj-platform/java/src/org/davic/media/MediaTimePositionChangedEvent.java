package org.davic.media;

import javax.media.Controller;
import javax.media.RestartingEvent;
import javax.media.Time;

public class MediaTimePositionChangedEvent extends RestartingEvent {
    public MediaTimePositionChangedEvent(Controller source) {
        this(source, 0, 0, 0, null);
    }

    public MediaTimePositionChangedEvent(Controller source, int previous, int current, int target, Time mediaTime) {
        super(source, previous, current, target, mediaTime);
    }
}
