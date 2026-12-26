package org.dvb.dsmcc;

import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.Serializable;
import org.davic.net.Locator;

/** A broadcast stream object. Discs hold only files, so none can be made. */
public class DSMCCStream implements Serializable {
    static final String NO_STREAMS = "no stream objects on a disc";

    public DSMCCStream(DSMCCObject object) throws NotLoadedException, IllegalObjectTypeException {
        if (!object.isLoaded()) throw new NotLoadedException(object.getPath());
        throw new IllegalObjectTypeException(object.getPath());
    }

    public DSMCCStream(String path) throws IOException, IllegalObjectTypeException {
        this(existing(new DSMCCObject(path)));
    }

    public DSMCCStream(String path, String name) throws IOException, IllegalObjectTypeException {
        this(existing(new DSMCCObject(path, name)));
    }

    private static DSMCCObject existing(DSMCCObject object) throws IOException {
        if (!object.exists()) throw new FileNotFoundException(object.getPath());
        object.synchronousLoad();
        return object;
    }

    public long getDuration() {
        throw new IllegalStateException(NO_STREAMS);
    }

    public long getNPT() throws MPEGDeliveryException {
        throw new IllegalStateException(NO_STREAMS);
    }

    public Locator getStreamLocator() {
        throw new IllegalStateException(NO_STREAMS);
    }

    public boolean isMPEGProgram() {
        throw new IllegalStateException(NO_STREAMS);
    }

    public boolean isAudio() {
        throw new IllegalStateException(NO_STREAMS);
    }

    public boolean isVideo() {
        throw new IllegalStateException(NO_STREAMS);
    }

    public boolean isData() {
        throw new IllegalStateException(NO_STREAMS);
    }

    public NPTRate getNPTRate() throws MPEGDeliveryException {
        throw new IllegalStateException(NO_STREAMS);
    }

    public void addNPTListener(NPTListener listener) {
        throw new IllegalStateException(NO_STREAMS);
    }

    public void removeNPTListener(NPTListener listener) {
        throw new IllegalStateException(NO_STREAMS);
    }
}
