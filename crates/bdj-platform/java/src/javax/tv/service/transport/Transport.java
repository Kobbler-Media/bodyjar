package javax.tv.service.transport;

import javax.tv.service.navigation.DeliverySystemType;

public interface Transport {
    void addServiceDetailsChangeListener(ServiceDetailsChangeListener serviceDetailsChangeListener);

    void removeServiceDetailsChangeListener(ServiceDetailsChangeListener serviceDetailsChangeListener);

    DeliverySystemType getDeliverySystemType();
}
