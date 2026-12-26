package org.dvb.dsmcc;

import java.util.EventListener;

public interface StreamEventListener extends EventListener {
    void receiveStreamEvent(StreamEvent streamEvent);
}
