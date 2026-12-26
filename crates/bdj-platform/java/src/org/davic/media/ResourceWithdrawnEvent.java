package org.davic.media;

import javax.media.Controller;
import javax.media.ControllerEvent;

public class ResourceWithdrawnEvent extends ControllerEvent {
    public ResourceWithdrawnEvent(Controller source) {
        super(source);
    }
}
