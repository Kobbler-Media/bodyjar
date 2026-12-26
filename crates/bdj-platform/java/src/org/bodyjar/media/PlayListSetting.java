package org.bodyjar.media;

import org.bluray.media.InvalidPlayListException;
import org.bluray.media.PlayListChangeControl;
import org.bluray.net.BDLocator;
import org.bluray.ti.PlayList;
import org.davic.net.InvalidLocatorException;

/** Which playlist the player plays. */
final class PlayListSetting extends PlayerControl implements PlayListChangeControl {
    private final DiscPlayer player;

    PlayListSetting(DiscPlayer player) {
        this.player = player;
    }

    public BDLocator getCurrentPlayList() {
        return player.source();
    }

    public void selectPlayList(BDLocator place) throws InvalidPlayListException, InvalidLocatorException {
        if (!place.isPlayListItem()) throw new InvalidLocatorException(place.toExternalForm());
        player.select(place);
    }

    public void selectPlayList(PlayList list) throws InvalidPlayListException {
        try {
            selectPlayList(new BDLocator(list.getLocator().toExternalForm()));
        } catch (InvalidLocatorException e) {
            throw new InvalidPlayListException(e.toString());
        }
    }
}
