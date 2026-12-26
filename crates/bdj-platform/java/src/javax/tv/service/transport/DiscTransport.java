package javax.tv.service.transport;

import javax.tv.service.navigation.DeliverySystemType;

/** The disc. Its services never change, so listeners are never called. */
public class DiscTransport implements Transport {
    public void addServiceDetailsChangeListener(ServiceDetailsChangeListener listener) {
    }

    public void removeServiceDetailsChangeListener(ServiceDetailsChangeListener listener) {
    }

    public DeliverySystemType getDeliverySystemType() {
        return org.bluray.ti.DeliverySystemType.BD_ROM;
    }
}
