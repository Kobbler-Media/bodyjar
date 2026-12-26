package org.bodyjar.media;

import java.util.Vector;
import javax.tv.locator.InvalidLocatorException;
import javax.tv.locator.Locator;
import javax.tv.media.MediaSelectFailedEvent;
import javax.tv.media.MediaSelectListener;
import javax.tv.media.MediaSelectSucceededEvent;
import org.bluray.media.StreamNotAvailableException;
import org.bluray.net.BDLocator;
import org.dvb.media.DVBMediaSelectControl;

/** Streams chosen by locators such as {@code bd://PLAYLIST:00001.A1:2}. */
final class StreamSelection extends PlayerControl implements DVBMediaSelectControl {
    private final DiscPlayer player;
    private final Listeners listeners = new Listeners();

    StreamSelection(DiscPlayer player) {
        this.player = player;
    }

    private StreamSetting setting(BDLocator place) {
        Class kind = null;
        if (place.getPrimaryVideoStreamNumber() > 0) kind = MainVideo.class;
        else if (place.getPrimaryAudioStreamNumber() > 0) kind = AudioSetting.Primary.class;
        else if (place.getSecondaryVideoStreamNumber() > 0) kind = PictureInPicture.class;
        else if (place.getSecondaryAudioStreamNumber() > 0) kind = AudioSetting.Secondary.class;
        else if (place.getPGTextStreamNumber() > 0) kind = SubtitleSetting.class;
        return kind == null ? null : (StreamSetting) player.find(kind);
    }

    private static int number(BDLocator place) {
        int[] all = {place.getPrimaryVideoStreamNumber(), place.getPrimaryAudioStreamNumber(),
            place.getSecondaryVideoStreamNumber(), place.getSecondaryAudioStreamNumber(),
            place.getPGTextStreamNumber()};
        int found = -1;
        for (int i = 0; i < all.length; i++) found = Math.max(found, all[i]);
        return found;
    }

    /** The locator, if it names one stream of what is playing. */
    private BDLocator checked(Locator locator) throws InvalidLocatorException {
        if (locator instanceof BDLocator) {
            BDLocator place = (BDLocator) locator;
            boolean here = (place.getPlayListId() < 0 || place.getPlayListId() == player.source().getPlayListId())
                && (place.getPlayItemId() < 0 || place.getPlayItemId() == player.playItem());
            if (here && place.getComponentTagsCount() == 1 && setting(place) != null) return place;
        }
        throw new InvalidLocatorException(locator);
    }

    public void select(Locator locator) throws InvalidLocatorException {
        BDLocator place = checked(locator);
        try {
            setting(place).selectStreamNumber(number(place));
        } catch (StreamNotAvailableException e) {
            listeners.post(new MediaSelectFailedEvent(player, new Locator[] {locator}));
            throw new InvalidLocatorException(locator);
        }
    }

    public void select(Locator[] locators) throws InvalidLocatorException {
        for (int i = 0; i < locators.length; i++) select(locators[i]);
    }

    /** Every kind of stream always has one selected, so adding one replaces it. */
    public void add(Locator locator) throws InvalidLocatorException {
        select(locator);
    }

    public void remove(Locator locator) throws InvalidLocatorException {
        checked(locator);
    }

    public void replace(Locator from, Locator to) throws InvalidLocatorException {
        BDLocator before = checked(from);
        if (setting(before) != setting(checked(to)) || setting(before).getCurrentStreamNumber() != number(before)) {
            throw new InvalidLocatorException(from);
        }
        select(to);
    }

    public void selectServiceMediaComponents(Locator locator) throws InvalidLocatorException {
        if (!(locator instanceof BDLocator)) throw new InvalidLocatorException(locator);
        BDLocator place = (BDLocator) locator;
        String[] tags = place.getComponentTags();
        for (int i = 0; i < tags.length; i++) select(stream(place, tags[i]));
    }

    private static BDLocator stream(BDLocator place, String tag) throws InvalidLocatorException {
        try {
            return new BDLocator(null, -1, place.getPlayListId(), place.getPlayItemId(), -1, new String[] {tag});
        } catch (org.davic.net.InvalidLocatorException e) {
            throw new InvalidLocatorException(place);
        }
    }

    public Locator[] getCurrentSelection() {
        Class[] kinds = {MainVideo.class, AudioSetting.Primary.class, SubtitleSetting.class,
            AudioSetting.Secondary.class, PictureInPicture.class};
        String[] tags = {"V1", "A1", "P", "A2", "V2"};
        Vector found = new Vector();
        for (int i = 0; i < kinds.length; i++) {
            StreamSetting setting = (StreamSetting) player.find(kinds[i]);
            if (setting.current() == null) continue;
            try {
                found.addElement(new BDLocator(null, -1, player.source().getPlayListId(), player.playItem(), -1,
                    new String[] {tags[i] + ":" + setting.getCurrentStreamNumber()}));
            } catch (org.davic.net.InvalidLocatorException e) {
                // A stream no locator can name is left out.
            }
        }
        return (Locator[]) found.toArray(new Locator[found.size()]);
    }

    public void addMediaSelectListener(MediaSelectListener listener) {
        listeners.add(listener);
    }

    public void removeMediaSelectListener(MediaSelectListener listener) {
        listeners.remove(listener);
    }

    void changed() {
        listeners.post(new MediaSelectSucceededEvent(player, getCurrentSelection()));
    }
}
