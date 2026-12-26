package org.bluray.media;

import java.util.EventListener;

public interface PlaybackListener extends EventListener {
    void markReached(PlaybackMarkEvent event);

    void playItemReached(PlaybackPlayItemEvent event);
}
