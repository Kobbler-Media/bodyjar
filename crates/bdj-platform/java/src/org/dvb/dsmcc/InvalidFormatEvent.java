package org.dvb.dsmcc;

public class InvalidFormatEvent extends AsynchronousLoadingEvent {
    public InvalidFormatEvent(DSMCCObject object) {
        super(object);
    }
}
