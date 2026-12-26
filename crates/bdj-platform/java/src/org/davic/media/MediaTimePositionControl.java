package org.davic.media;

import javax.media.Control;
import javax.media.Time;

public interface MediaTimePositionControl extends Control {
    Time setMediaTimePosition(Time time);

    Time getMediaTimePosition();
}
