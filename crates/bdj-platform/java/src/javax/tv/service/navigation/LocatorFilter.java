package javax.tv.service.navigation;

import javax.tv.locator.InvalidLocatorException;
import javax.tv.locator.Locator;
import javax.tv.service.Service;

public final class LocatorFilter extends ServiceFilter {
    private final Locator[] locators;
    private final int[] titles;

    public LocatorFilter(Locator[] locators) throws InvalidLocatorException {
        this.locators = locators;
        titles = new int[locators.length];
        for (int i = 0; i < titles.length; i++) {
            if (locators[i] == null) throw new InvalidLocatorException(null);
            titles[i] = Titles.parse(locators[i]).getTitleNumber();
        }
    }

    public Locator[] getFilterValue() {
        return locators;
    }

    public boolean accept(Service service) {
        int title = Titles.number(service);
        for (int i = 0; i < titles.length; i++) {
            if (title >= 0 && titles[i] == title) return true;
        }
        return false;
    }
}
