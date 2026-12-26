package org.davic.resources;

import java.util.EventListener;

public interface ResourceStatusListener extends EventListener {
    void statusChanged(ResourceStatusEvent e);
}
