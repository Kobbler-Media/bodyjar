package org.bluray.ti;

public interface PlayList {
    String getFileName();

    int getId();

    PlayItem[] getPlayItems();
}
