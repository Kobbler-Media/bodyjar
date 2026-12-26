package javax.tv.service.transport;

import javax.tv.service.SIChangeType;

public class TransportStreamChangeEvent extends TransportSIChangeEvent {
    public TransportStreamChangeEvent(TransportStreamCollection collection, SIChangeType type, TransportStream element) {
        super(collection, type, element);
    }

    public TransportStreamCollection getTransportStreamCollection() {
        return (TransportStreamCollection) getSource();
    }

    public TransportStream getTransportStream() {
        return (TransportStream) getSIElement();
    }
}
