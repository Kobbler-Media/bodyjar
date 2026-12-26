package org.dvb.dsmcc;

public class LoadingAbortedEvent extends AsynchronousLoadingEvent {
    public LoadingAbortedEvent(DSMCCObject object) {
        super(object);
    }
}
