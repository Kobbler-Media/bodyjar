package org.bluray.media;

import javax.media.Control;
import org.bluray.net.BDLocator;
import org.bluray.ti.PlayList;
import org.davic.net.InvalidLocatorException;

public interface PlayListChangeControl extends Control {
    void selectPlayList(PlayList list) throws InvalidPlayListException;

    void selectPlayList(BDLocator place) throws InvalidPlayListException, InvalidLocatorException;

    BDLocator getCurrentPlayList();
}
