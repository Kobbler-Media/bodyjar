package org.dvb.dsmcc;

import java.util.EventListener;

public interface ObjectChangeEventListener extends EventListener {
    void receiveObjectChangeEvent(ObjectChangeEvent objectChangeEvent);
}
