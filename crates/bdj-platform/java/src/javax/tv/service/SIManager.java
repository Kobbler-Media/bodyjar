package javax.tv.service;

import javax.tv.locator.InvalidLocatorException;
import javax.tv.locator.Locator;
import javax.tv.service.navigation.ServiceFilter;
import javax.tv.service.navigation.ServiceList;
import javax.tv.service.transport.Transport;

public abstract class SIManager {
    protected SIManager() {
    }

    public static SIManager createInstance() {
        return DiscServices.createInstance();
    }

    public abstract void setPreferredLanguage(String language);

    public abstract String getPreferredLanguage();

    public abstract void registerInterest(Locator locator, boolean active) throws InvalidLocatorException;

    public abstract String[] getSupportedDimensions();

    public abstract RatingDimension getRatingDimension(String name) throws SIException;

    public abstract Transport[] getTransports();

    public abstract SIRequest retrieveSIElement(Locator locator, SIRequestor requestor)
        throws InvalidLocatorException;

    public abstract Service getService(Locator locator) throws InvalidLocatorException;

    public abstract SIRequest retrieveServiceDetails(Locator locator, SIRequestor requestor)
        throws InvalidLocatorException;

    public abstract SIRequest retrieveProgramEvent(Locator locator, SIRequestor requestor)
        throws InvalidLocatorException;

    public abstract ServiceList filterServices(ServiceFilter filter);
}
