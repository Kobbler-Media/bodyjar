package org.dvb.dsmcc;

import java.util.EventObject;

public class StreamEvent extends EventObject {
    private final long npt;
    private final String name;
    private final int id;
    private final byte[] data;

    public StreamEvent(DSMCCStreamEvent source, long npt, String name, int id, byte[] data) {
        super(source);
        this.npt = npt;
        this.name = name;
        this.id = id;
        this.data = data;
    }

    public long getEventNPT() {
        return npt;
    }

    public String getEventName() {
        return name;
    }

    public int getEventId() {
        return id;
    }

    public byte[] getEventData() {
        return data;
    }

    public Object getSource() {
        return super.getSource();
    }
}
