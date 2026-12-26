package javax.tv.service.transport;

import javax.tv.service.SIChangeEvent;
import javax.tv.service.SIChangeType;
import javax.tv.service.SIElement;

public abstract class TransportSIChangeEvent extends SIChangeEvent {
    public TransportSIChangeEvent(Transport transport, SIChangeType type, SIElement element) {
        super(transport, type, element);
    }

    public Transport getTransport() {
        return (Transport) getSource();
    }
}
