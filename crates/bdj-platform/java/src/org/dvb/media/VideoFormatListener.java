package org.dvb.media;

import java.util.EventListener;

public interface VideoFormatListener extends EventListener {
    void receiveVideoFormatEvent(VideoFormatEvent videoFormatEvent);
}
