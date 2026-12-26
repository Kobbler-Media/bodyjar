package org.dvb.dsmcc;

public class InsufficientResourcesEvent extends AsynchronousLoadingEvent {
    public InsufficientResourcesEvent(DSMCCObject object) {
        super(object);
    }
}
