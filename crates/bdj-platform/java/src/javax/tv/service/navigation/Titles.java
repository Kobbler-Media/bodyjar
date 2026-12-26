package javax.tv.service.navigation;

import javax.tv.locator.InvalidLocatorException;
import javax.tv.locator.Locator;
import javax.tv.service.Service;
import org.bluray.net.BDLocator;

/** Title numbers of disc locators and services. */
final class Titles {
    private Titles() {
    }

    static BDLocator parse(Locator locator) throws InvalidLocatorException {
        if (locator instanceof BDLocator) return (BDLocator) locator;
        try {
            return new BDLocator(locator.toExternalForm());
        } catch (org.davic.net.InvalidLocatorException e) {
            throw new InvalidLocatorException(locator, "not a disc locator");
        }
    }

    static int number(Service service) {
        try {
            return parse(service.getLocator()).getTitleNumber();
        } catch (InvalidLocatorException e) {
            return BDLocator.NOTLOCATED;
        }
    }
}
