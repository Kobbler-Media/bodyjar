package javax.tv.service.navigation;

import javax.tv.service.Service;
import javax.tv.service.ServiceType;

public final class ServiceTypeFilter extends ServiceFilter {
    private final ServiceType type;

    public ServiceTypeFilter(ServiceType type) {
        if (type == null) throw new NullPointerException("type");
        this.type = type;
    }

    public ServiceType getFilterValue() {
        return type;
    }

    public boolean accept(Service service) {
        return service.getServiceType() == type;
    }
}
