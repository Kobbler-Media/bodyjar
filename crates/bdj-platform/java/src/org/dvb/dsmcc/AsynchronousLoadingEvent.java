package org.dvb.dsmcc;

import java.util.EventObject;

public abstract class AsynchronousLoadingEvent extends EventObject {
    public AsynchronousLoadingEvent(DSMCCObject object) {
        super(object);
    }

    public Object getSource() {
        return super.getSource();
    }
}
