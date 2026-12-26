package org.davic.media;

import java.util.EventListener;

public interface MediaTimeEventListener extends EventListener {
    void receiveMediaTimeEvent(MediaTimeEvent mediaTimeEvent);
}
