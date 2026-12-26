package org.bodyjar;

import java.util.EventObject;
import javax.tv.service.selection.ServiceContextEvent;
import javax.tv.service.selection.ServiceContextListener;
import org.dvb.application.AppsDatabaseEvent;
import org.dvb.application.AppsDatabaseEventListener;

/** Tells a listener of a title change. The platform makes these and fills in the fields. */
final class TitleEventCallback extends Callback {
    private Object listener;
    private EventObject event;

    protected void call() {
        if (event instanceof AppsDatabaseEvent) {
            ((AppsDatabaseEventListener) listener).newDatabase((AppsDatabaseEvent) event);
        } else {
            ((ServiceContextListener) listener).receiveServiceContextEvent((ServiceContextEvent) event);
        }
    }
}
