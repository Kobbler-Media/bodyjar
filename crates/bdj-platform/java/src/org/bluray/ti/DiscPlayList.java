package org.bluray.ti;

import java.util.Date;
import javax.tv.locator.Locator;
import javax.tv.service.ServiceInformationType;
import org.bluray.net.BDLocator;
import org.davic.net.InvalidLocatorException;
import org.bodyjar.DiscTitles;

public class DiscPlayList implements PlayList {
    private final int id;
    private final Title service;

    DiscPlayList(int id, Title service) {
        this.id = id;
        this.service = service;
    }

    public String getFileName() {
        String digits = Integer.toString(id);
        return "00000".substring(digits.length()) + digits;
    }

    public int getId() {
        return id;
    }

    public PlayItem[] getPlayItems() {
        PlayItem[] items = new PlayItem[DiscTitles.playItems(id)];
        for (int i = 0; i < items.length; i++) items[i] = new DiscPlayItem(id, i, service);
        return items;
    }

    public Locator getLocator() {
        try {
            return new BDLocator(null, -1, id);
        } catch (InvalidLocatorException e) {
            return null;
        }
    }

    public ServiceInformationType getServiceInformationType() {
        return TitleInformationType.BD_ROM;
    }

    /** The disc does not say when it was made. */
    public Date getUpdateTime() {
        return null;
    }

    public boolean equals(Object other) {
        return other instanceof DiscPlayList && ((DiscPlayList) other).id == id;
    }

    public int hashCode() {
        return id;
    }
}
