package javax.tv.service.navigation;

import javax.tv.service.SIChangeType;

public class ServiceComponentChangeEvent extends ServiceDetailsSIChangeEvent {
    public ServiceComponentChangeEvent(ServiceDetails details, SIChangeType type, ServiceComponent component) {
        super(details, type, component);
    }

    public ServiceComponent getServiceComponent() {
        return (ServiceComponent) getSIElement();
    }
}
