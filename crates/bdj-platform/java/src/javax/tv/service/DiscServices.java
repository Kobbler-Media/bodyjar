package javax.tv.service;

import java.util.Vector;
import javax.tv.locator.InvalidLocatorException;
import javax.tv.locator.Locator;
import javax.tv.service.navigation.ServiceFilter;
import javax.tv.service.navigation.ServiceList;
import javax.tv.service.navigation.TitleList;
import javax.tv.service.transport.Transport;
import javax.tv.service.transport.DiscTransport;
import org.bluray.net.BDLocator;
import org.bluray.ti.DiscTitle;
import org.bodyjar.DiscTitles;

/** Service information of a disc: its titles are the services. */
public class DiscServices extends SIManager {
    private static DiscServices instance;

    private String language;

    protected DiscServices() {
    }

    public static synchronized SIManager createInstance() {
        if (instance == null) instance = new DiscServices();
        return instance;
    }

    public static synchronized void shutdown() {
        instance = null;
    }

    public ServiceList filterServices(ServiceFilter filter) {
        Vector titles = new Vector();
        int[] numbers = DiscTitles.numbers();
        for (int i = 0; i < numbers.length; i++) {
            try {
                titles.add(new DiscTitle(numbers[i]));
            } catch (SIException e) {
                // The index changed under us; the title is gone.
            }
        }
        Service[] all = new Service[titles.size()];
        titles.copyInto(all);
        return new TitleList(all).filterServices(filter);
    }

    public Service getService(Locator locator) throws InvalidLocatorException {
        try {
            int title = new BDLocator(locator.toExternalForm()).getTitleNumber();
            if (title >= 0) return new DiscTitle(title);
        } catch (org.davic.net.InvalidLocatorException e) {
            throw new InvalidLocatorException(locator, "not a disc locator");
        } catch (SIException e) {
            throw new InvalidLocatorException(locator, "no such title");
        }
        throw new InvalidLocatorException(locator, "names no title");
    }

    public String getPreferredLanguage() {
        return language;
    }

    public void setPreferredLanguage(String language) {
        this.language = language;
    }

    public String[] getSupportedDimensions() {
        return new String[] {ParentalLevels.dimensionName};
    }

    public RatingDimension getRatingDimension(String name) throws SIException {
        if (!name.equals(ParentalLevels.dimensionName)) throw new SIException("no dimension " + name);
        return new ParentalLevels();
    }

    public Transport[] getTransports() {
        return new Transport[] {new DiscTransport()};
    }

    /** Only a hint of what to cache; everything on the disc is at hand. */
    public void registerInterest(Locator locator, boolean active) throws InvalidLocatorException {
        if (active) getService(locator);
    }

    /** The disc carries no broadcast tables: the request is answered with a failure. */
    private static SIRequest unavailable(SIRequestor requestor) {
        requestor.notifyFailure(SIRequestFailureType.DATA_UNAVAILABLE);
        return new SIRequest() {
            public boolean cancel() {
                return false;
            }
        };
    }

    public SIRequest retrieveProgramEvent(Locator locator, SIRequestor requestor) {
        return unavailable(requestor);
    }

    public SIRequest retrieveSIElement(Locator locator, SIRequestor requestor) {
        return unavailable(requestor);
    }

    public SIRequest retrieveServiceDetails(Locator locator, SIRequestor requestor) {
        return unavailable(requestor);
    }
}
