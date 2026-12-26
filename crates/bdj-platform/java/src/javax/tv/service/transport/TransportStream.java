package javax.tv.service.transport;

import javax.tv.service.SIElement;

public interface TransportStream extends SIElement {
    int getTransportStreamID();

    String getDescription();
}
