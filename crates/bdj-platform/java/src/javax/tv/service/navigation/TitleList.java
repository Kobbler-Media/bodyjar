package javax.tv.service.navigation;

import java.util.Arrays;
import java.util.List;
import javax.tv.locator.InvalidLocatorException;
import javax.tv.locator.Locator;
import javax.tv.service.Service;

/** Titles of the disc; a list never changes. */
public final class TitleList implements ServiceList {
    private final Service[] titles;

    public TitleList(Service[] titles) {
        this.titles = titles;
    }

    private List view() {
        return Arrays.asList(titles);
    }

    /** Titles have no names of their own; their numbers order them. */
    public ServiceList sortByName() {
        Service[] sorted = new Service[titles.length];
        for (int count = 0; count < sorted.length; count++) {
            int number = Titles.number(titles[count]);
            int at = count;
            for (; at > 0 && Titles.number(sorted[at - 1]) > number; at--) sorted[at] = sorted[at - 1];
            sorted[at] = titles[count];
        }
        return new TitleList(sorted);
    }

    public ServiceList sortByNumber() throws SortNotAvailableException {
        return sortByName();
    }

    public Service findService(Locator locator) throws InvalidLocatorException {
        int wanted = Titles.parse(locator).getTitleNumber();
        if (wanted < 0) throw new InvalidLocatorException(locator, "names no title");
        int at = titles.length - 1;
        while (at >= 0 && Titles.number(titles[at]) != wanted) at--;
        return at < 0 ? null : titles[at];
    }

    public ServiceList filterServices(ServiceFilter filter) {
        if (filter == null) return this;
        Service[] accepted = new Service[titles.length];
        int count = 0;
        for (int i = 0; i < titles.length; i++) {
            if (filter.accept(titles[i])) accepted[count++] = titles[i];
        }
        Service[] exact = new Service[count];
        System.arraycopy(accepted, 0, exact, 0, count);
        return new TitleList(exact);
    }

    public ServiceIterator createServiceIterator() {
        return new TitleIterator(titles);
    }

    public boolean contains(Service service) {
        return indexOf(service) >= 0;
    }

    public int indexOf(Service service) {
        return view().indexOf(service);
    }

    public int size() {
        return titles.length;
    }

    public Service getService(int index) {
        return titles[index];
    }

    public boolean equals(Object other) {
        return other instanceof TitleList && Arrays.equals(titles, ((TitleList) other).titles);
    }

    public int hashCode() {
        return view().hashCode();
    }
}
