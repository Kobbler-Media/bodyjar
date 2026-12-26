package org.dvb.dsmcc;

public class ServiceXFRErrorEvent extends AsynchronousLoadingEvent {
    private final ServiceXFRReference reference;

    public ServiceXFRErrorEvent(DSMCCObject object, ServiceXFRReference reference) {
        super(object);
        this.reference = reference;
    }

    public ServiceXFRReference getServiceXFR() {
        return reference;
    }
}
