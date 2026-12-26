package org.dvb.dsmcc;

public class NotEntitledEvent extends AsynchronousLoadingEvent {
    public NotEntitledEvent(DSMCCObject object) {
        super(object);
    }
}
