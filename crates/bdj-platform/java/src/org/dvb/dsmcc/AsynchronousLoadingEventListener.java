package org.dvb.dsmcc;

import java.util.EventListener;

public interface AsynchronousLoadingEventListener extends EventListener {
    void receiveEvent(AsynchronousLoadingEvent asynchronousLoadingEvent);
}
