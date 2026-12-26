package javax.tv.service.navigation;

import javax.tv.service.SIChangeEvent;
import javax.tv.service.SIChangeType;
import javax.tv.service.SIElement;

public abstract class ServiceDetailsSIChangeEvent extends SIChangeEvent {
    public ServiceDetailsSIChangeEvent(ServiceDetails details, SIChangeType type, SIElement element) {
        super(details, type, element);
    }

    public ServiceDetails getServiceDetails() {
        return (ServiceDetails) getSource();
    }
}
