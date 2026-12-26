package org.bluray.ti;

import javax.tv.locator.Locator;
import javax.tv.service.SIException;
import javax.tv.service.SIRequest;
import javax.tv.service.SIRequestFailureType;
import javax.tv.service.SIRequestor;
import javax.tv.service.ServiceType;
import org.bluray.net.BDLocator;
import org.davic.net.InvalidLocatorException;
import org.bodyjar.DiscTitles;

public class DiscTitle implements Title {
    private static final int SUSPENDED = 65534;
    private static final int FIRST_PLAY = 65535;

    // ti.rs builds the running title around this field.
    private int titleNum;

    public DiscTitle(int titleNum) throws SIException {
        if (!DiscTitles.exists(titleNum)) throw new SIException("no title " + titleNum);
        this.titleNum = titleNum;
    }

    public int getTitleNum() {
        return titleNum;
    }

    public PlayList[] getPlayLists() {
        int[] numbers = DiscTitles.playLists(titleNum);
        PlayList[] lists = new PlayList[numbers.length];
        for (int i = 0; i < lists.length; i++) lists[i] = new DiscPlayList(numbers[i], this);
        return lists;
    }

    public boolean hasAutoPlayList() {
        return DiscTitles.autostartsPlayList(titleNum);
    }

    public Locator getLocator() {
        try {
            return new BDLocator(null, titleNum, -1);
        } catch (InvalidLocatorException e) {
            return null;
        }
    }

    public String getName() {
        switch (titleNum) {
            case 0: return "Top Menu";
            case SUSPENDED: return "Suspended Title";
            case FIRST_PLAY: return "First Playback";
            default: return "Title " + titleNum;
        }
    }

    public ServiceType getServiceType() {
        String name = DiscTitles.type(titleNum);
        ServiceType[] types = {TitleType.BDJ_INTERACTIVE, TitleType.BDJ_MOVIE,
            TitleType.HDMV_INTERACTIVE, TitleType.HDMV_MOVIE};
        for (int i = 0; i < types.length; i++) {
            if (types[i].toString().equals(name)) return types[i];
        }
        return ServiceType.UNKNOWN;
    }

    public boolean hasMultipleInstances() {
        return false;
    }

    /** The disc describes its titles no further. */
    public SIRequest retrieveDetails(SIRequestor requestor) {
        requestor.notifyFailure(SIRequestFailureType.DATA_UNAVAILABLE);
        return new SIRequest() {
            public boolean cancel() {
                return false;
            }
        };
    }

    public boolean equals(Object other) {
        return other instanceof DiscTitle && ((DiscTitle) other).titleNum == titleNum;
    }

    public int hashCode() {
        return titleNum;
    }
}
