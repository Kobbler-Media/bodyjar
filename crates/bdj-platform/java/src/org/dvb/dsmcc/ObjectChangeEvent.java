package org.dvb.dsmcc;

import java.util.EventObject;

public class ObjectChangeEvent extends EventObject {
    private final int version;

    public ObjectChangeEvent(DSMCCObject object, int version) {
        super(object);
        this.version = version;
    }

    public int getNewVersionNumber() {
        return version;
    }

    public Object getSource() {
        return super.getSource();
    }
}
