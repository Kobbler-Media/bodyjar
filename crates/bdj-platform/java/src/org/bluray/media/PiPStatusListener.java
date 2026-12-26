package org.bluray.media;

import java.util.EventListener;

public interface PiPStatusListener extends EventListener {
    void piPStatusChange(PiPStatusEvent piPStatusEvent);
}
