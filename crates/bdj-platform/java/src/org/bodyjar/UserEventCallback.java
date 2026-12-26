package org.bodyjar;

import org.dvb.event.UserEvent;
import org.dvb.event.UserEventListener;

/** Tells a listener of a key. The platform makes these and fills in the fields. */
final class UserEventCallback extends Callback {
    private UserEventListener listener;
    private UserEvent event;

    protected void call() {
        listener.userEventReceived(event);
    }
}
