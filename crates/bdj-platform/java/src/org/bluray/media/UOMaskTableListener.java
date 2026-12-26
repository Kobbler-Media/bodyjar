package org.bluray.media;

import java.util.EventListener;

public interface UOMaskTableListener extends EventListener {
    void receiveUOMaskTableChangedEvent(UOMaskTableChangedEvent event);

    void receiveUOMaskedEvent(UOMaskedEvent event);
}
