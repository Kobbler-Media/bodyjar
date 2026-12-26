package org.dvb.dsmcc;

import java.io.IOException;

public class DSMCCStreamEvent extends DSMCCStream {
    public DSMCCStreamEvent(DSMCCObject object) throws NotLoadedException, IllegalObjectTypeException {
        super(object);
    }

    public DSMCCStreamEvent(String path) throws IOException, IllegalObjectTypeException {
        super(path);
    }

    public DSMCCStreamEvent(String path, String name) throws IOException, IllegalObjectTypeException {
        super(path, name);
    }

    public synchronized int subscribe(String name, StreamEventListener listener)
            throws UnknownEventException, InsufficientResourcesException {
        throw new IllegalStateException(NO_STREAMS);
    }

    public synchronized void unsubscribe(int id, StreamEventListener listener) throws UnknownEventException {
        throw new IllegalStateException(NO_STREAMS);
    }

    public synchronized void unsubscribe(String name, StreamEventListener listener) throws UnknownEventException {
        throw new IllegalStateException(NO_STREAMS);
    }

    public String[] getEventList() {
        throw new IllegalStateException(NO_STREAMS);
    }
}
