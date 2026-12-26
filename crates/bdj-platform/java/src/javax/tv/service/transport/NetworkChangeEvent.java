package javax.tv.service.transport;

import javax.tv.service.SIChangeType;

public class NetworkChangeEvent extends TransportSIChangeEvent {
    public NetworkChangeEvent(NetworkCollection collection, SIChangeType type, Network element) {
        super(collection, type, element);
    }

    public NetworkCollection getNetworkCollection() {
        return (NetworkCollection) getSource();
    }

    public Network getNetwork() {
        return (Network) getSIElement();
    }
}
