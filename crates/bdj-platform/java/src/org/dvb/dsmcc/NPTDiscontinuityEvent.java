package org.dvb.dsmcc;

public class NPTDiscontinuityEvent extends NPTStatusEvent {
    private final long last;
    private final long first;

    public NPTDiscontinuityEvent(DSMCCStream stream, long last, long first) {
        super(stream);
        this.last = last;
        this.first = first;
    }

    public long getLastNPT() {
        return last;
    }

    public long getFirstNPT() {
        return first;
    }
}
