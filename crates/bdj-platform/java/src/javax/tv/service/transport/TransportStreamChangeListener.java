package javax.tv.service.transport;

import javax.tv.service.SIChangeListener;

public interface TransportStreamChangeListener extends SIChangeListener {
    void notifyChange(TransportStreamChangeEvent transportStreamChangeEvent);
}
