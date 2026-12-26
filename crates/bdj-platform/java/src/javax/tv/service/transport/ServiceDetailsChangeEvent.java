package javax.tv.service.transport;

import javax.tv.service.SIChangeType;
import javax.tv.service.navigation.ServiceDetails;

public class ServiceDetailsChangeEvent extends TransportSIChangeEvent {
    public ServiceDetailsChangeEvent(Transport transport, SIChangeType type, ServiceDetails details) {
        super(transport, type, details);
    }

    public ServiceDetails getServiceDetails() {
        return (ServiceDetails) getSIElement();
    }
}
