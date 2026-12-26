package org.dvb.dsmcc;

public class InvalidPathnameEvent extends AsynchronousLoadingEvent {
    public InvalidPathnameEvent(DSMCCObject object) {
        super(object);
    }
}
