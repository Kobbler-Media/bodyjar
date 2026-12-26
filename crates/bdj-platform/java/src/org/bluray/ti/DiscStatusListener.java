package org.bluray.ti;

import java.util.EventListener;

public interface DiscStatusListener extends EventListener {
    void receiveDiscStatusEvent(DiscStatusEvent discStatusEvent);
}
