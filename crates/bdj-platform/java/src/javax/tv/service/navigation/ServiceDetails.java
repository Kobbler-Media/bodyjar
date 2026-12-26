package javax.tv.service.navigation;

import javax.tv.service.SIElement;
import javax.tv.service.SIRequest;
import javax.tv.service.SIRequestor;
import javax.tv.service.Service;
import javax.tv.service.ServiceType;
import javax.tv.service.guide.ProgramSchedule;

public interface ServiceDetails extends SIElement, CAIdentification {
    SIRequest retrieveServiceDescription(SIRequestor sIRequestor);

    ServiceType getServiceType();

    SIRequest retrieveComponents(SIRequestor sIRequestor);

    ProgramSchedule getProgramSchedule();

    String getLongName();

    Service getService();

    void addServiceComponentChangeListener(ServiceComponentChangeListener serviceComponentChangeListener);

    void removeServiceComponentChangeListener(ServiceComponentChangeListener serviceComponentChangeListener);

    DeliverySystemType getDeliverySystemType();
}
