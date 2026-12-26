package org.bluray.media;

import java.util.EventObject;

public class PlaybackPlayItemEvent extends EventObject {
    private final int playItem;

    public PlaybackPlayItemEvent(PlaybackControl source, int playItem) {
        super(source);
        this.playItem = playItem;
    }

    public int getPlayItem() {
        return playItem;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",playItem=" + playItem + "]";
    }
}
