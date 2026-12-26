package javax.tv.service.navigation;

import javax.tv.service.Service;

public abstract class ServiceFilter {
    public abstract boolean accept(Service service);
}
