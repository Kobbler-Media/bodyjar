package org.bluray.media;

import java.util.EventListener;

public interface AngleChangeListener extends EventListener {
    void angleChange(AngleChangeEvent event);
}
