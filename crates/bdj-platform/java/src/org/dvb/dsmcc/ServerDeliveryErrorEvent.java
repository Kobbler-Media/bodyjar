package org.dvb.dsmcc;

public class ServerDeliveryErrorEvent extends AsynchronousLoadingEvent {
    public ServerDeliveryErrorEvent(DSMCCObject object) {
        super(object);
    }
}
