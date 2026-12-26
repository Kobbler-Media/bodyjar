package org.bluray.ti;

import java.util.Date;
import javax.tv.locator.Locator;
import javax.tv.service.ServiceInformationType;
import javax.tv.service.navigation.ServiceComponent;
import org.bluray.net.BDLocator;
import org.davic.net.InvalidLocatorException;
import org.bodyjar.DiscTitles;

public class DiscPlayItem implements PlayItem {
    private static final int FIELDS = 5;

    private final int playlistId;
    private final int playitemId;
    private final Title service;

    DiscPlayItem(int playlistId, int playitemId, Title service) {
        this.playlistId = playlistId;
        this.playitemId = playitemId;
        this.service = service;
    }

    public int getPlayItemId() {
        return playitemId;
    }

    public int getPlayListId() {
        return playlistId;
    }

    Title getTitle() {
        return service;
    }

    public Locator getLocator() {
        try {
            return new BDLocator(null, -1, playlistId, playitemId, -1, null);
        } catch (InvalidLocatorException e) {
            return null;
        }
    }

    public ServiceComponent[] getComponents() {
        String[] streams = DiscTitles.streams(playlistId, playitemId);
        ServiceComponent[] all = new ServiceComponent[streams.length / FIELDS];
        for (int i = 0; i < all.length; i++) {
            int at = i * FIELDS;
            all[i] = new DiscStream(this, streams[at], Integer.parseInt(streams[at + 1]),
                streams[at + 2], streams[at + 3], Integer.parseInt(streams[at + 4]));
        }
        return all;
    }

    public ServiceInformationType getServiceInformationType() {
        return TitleInformationType.BD_ROM;
    }

    /** The disc does not say when it was made. */
    public Date getUpdateTime() {
        return null;
    }

    public boolean equals(Object other) {
        return other instanceof DiscPlayItem && ((DiscPlayItem) other).playlistId == playlistId
            && ((DiscPlayItem) other).playitemId == playitemId;
    }

    public int hashCode() {
        return 31 * playlistId + playitemId;
    }
}
