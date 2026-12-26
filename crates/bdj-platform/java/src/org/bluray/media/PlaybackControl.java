package org.bluray.media;

import javax.media.Control;

public interface PlaybackControl extends Control {
    int ENTRYMARK = 1;
    int LINKPOINT = 2;

    void addPlaybackControlListener(PlaybackListener listener);

    void removePlaybackControlListener(PlaybackListener listener);

    void skipToMark(int mark);

    boolean skipToNextMark(int type);

    boolean skipToPreviousMark(int type);

    void skipToPlayItem(int item);
}
