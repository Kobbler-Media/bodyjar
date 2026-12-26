package org.davic.media;

import javax.media.Controller;
import javax.media.ControllerEvent;

public class MediaPresentedEvent extends ControllerEvent {
    public MediaPresentedEvent(Controller source) {
        super(source);
    }
}
