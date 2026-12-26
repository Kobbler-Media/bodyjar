package org.dvb.dsmcc;

import java.util.EventListener;

public interface NPTListener extends EventListener {
    void receiveRateChangedEvent(NPTRateChangeEvent nPTRateChangeEvent);

    void receiveNPTStatusEvent(NPTStatusEvent nPTStatusEvent);
}
