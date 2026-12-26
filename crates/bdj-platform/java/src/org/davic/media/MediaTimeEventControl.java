package org.davic.media;

import javax.media.Control;

public interface MediaTimeEventControl extends Control {
    void notifyWhen(MediaTimeEventListener mediaTimeEventListener, long value, int value2);

    void notifyWhen(MediaTimeEventListener mediaTimeEventListener, long value);
}
