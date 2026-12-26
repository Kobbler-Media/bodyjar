package javax.tv.service.navigation;

import javax.tv.service.SIChangeListener;

public interface ServiceComponentChangeListener extends SIChangeListener {
    void notifyChange(ServiceComponentChangeEvent serviceComponentChangeEvent);
}
