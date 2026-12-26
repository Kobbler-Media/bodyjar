package javax.tv.service.navigation;

import javax.tv.locator.InvalidLocatorException;
import javax.tv.service.SIElement;
import javax.tv.service.Service;
import org.bluray.net.BDLocator;
import org.bluray.ti.PlayItem;
import org.bluray.ti.PlayList;
import org.bluray.ti.Title;

/** Accepts the titles that contain an element. */
public final class SIElementFilter extends ServiceFilter {
    private final SIElement element;
    private final BDLocator place;

    public SIElementFilter(SIElement element) throws FilterNotSupportedException {
        this.element = element;
        try {
            place = Titles.parse(element.getLocator());
        } catch (InvalidLocatorException e) {
            throw new FilterNotSupportedException("not on the disc");
        }
    }

    public SIElement getFilterValue() {
        return element;
    }

    public boolean accept(Service service) {
        if (!(service instanceof Title)) return false;
        if (!(element instanceof PlayList) && !(element instanceof PlayItem)) {
            return place.getTitleNumber() >= 0 && place.getTitleNumber() == Titles.number(service);
        }
        PlayList[] lists = ((Title) service).getPlayLists();
        for (int i = 0; i < lists.length; i++) {
            if (lists[i].getId() != place.getPlayListId()) continue;
            return element instanceof PlayList || place.getPlayItemId() < lists[i].getPlayItems().length;
        }
        return false;
    }
}
