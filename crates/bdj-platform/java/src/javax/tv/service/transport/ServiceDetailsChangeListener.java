package javax.tv.service.transport;

import javax.tv.service.SIChangeListener;

public interface ServiceDetailsChangeListener extends SIChangeListener {
    void notifyChange(ServiceDetailsChangeEvent serviceDetailsChangeEvent);
}
