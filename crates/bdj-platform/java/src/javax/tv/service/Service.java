package javax.tv.service;

import javax.tv.locator.Locator;

public interface Service {
    SIRequest retrieveDetails(SIRequestor sIRequestor);

    String getName();

    boolean hasMultipleInstances();

    ServiceType getServiceType();

    Locator getLocator();

    boolean equals(Object object);

    int hashCode();
}
