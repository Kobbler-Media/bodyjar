package org.davic.media;

import javax.media.Controller;
import javax.media.ControllerEvent;

public class ResourceReturnedEvent extends ControllerEvent {
    public ResourceReturnedEvent(Controller source) {
        super(source);
    }
}
