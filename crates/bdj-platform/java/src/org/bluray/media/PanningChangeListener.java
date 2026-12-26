package org.bluray.media;

import java.util.EventListener;

public interface PanningChangeListener extends EventListener {
    void panningChange(PanningChangeEvent panningChangeEvent);
}
