package javax.tv.service;

import javax.tv.locator.Locator;

public interface SIElement extends SIRetrievable {
    Locator getLocator();

    boolean equals(Object object);

    int hashCode();

    ServiceInformationType getServiceInformationType();
}
