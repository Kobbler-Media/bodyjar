package org.bluray.ti;

import javax.tv.service.SIElement;

public interface PlayList extends SIElement {
    String getFileName();

    int getId();

    PlayItem[] getPlayItems();
}
