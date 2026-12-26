package org.bluray.media;

import java.util.EventObject;

public class PlaybackMarkEvent extends EventObject {
    private final int mark;

    public PlaybackMarkEvent(PlaybackControl source, int mark) {
        super(source);
        this.mark = mark;
    }

    public int getMark() {
        return mark;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",mark=" + mark + "]";
    }
}
