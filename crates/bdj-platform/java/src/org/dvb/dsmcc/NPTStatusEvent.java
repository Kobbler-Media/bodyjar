package org.dvb.dsmcc;

import java.util.EventObject;

public abstract class NPTStatusEvent extends EventObject {
    public NPTStatusEvent(DSMCCStream stream) {
        super(stream);
    }

    public Object getSource() {
        return super.getSource();
    }
}
