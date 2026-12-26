package org.dvb.dsmcc;

import java.util.EventObject;

public class NPTRateChangeEvent extends EventObject {
    private final NPTRate rate;

    public NPTRateChangeEvent(DSMCCStream stream, NPTRate rate) {
        super(stream);
        this.rate = rate;
    }

    public NPTRate getRate() {
        return rate;
    }

    public Object getSource() {
        return super.getSource();
    }
}
