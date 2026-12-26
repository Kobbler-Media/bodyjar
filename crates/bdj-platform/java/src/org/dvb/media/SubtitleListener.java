package org.dvb.media;

import java.util.EventListener;
import java.util.EventObject;

public interface SubtitleListener extends EventListener {
    void subtitleStatusChanged(EventObject eventObject);
}
