package javax.tv.service.transport;

import javax.tv.service.SIChangeListener;

public interface NetworkChangeListener extends SIChangeListener {
    void notifyChange(NetworkChangeEvent networkChangeEvent);
}
