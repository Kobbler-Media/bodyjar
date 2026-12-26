package org.dvb.dsmcc;

import java.io.File;
import java.io.InterruptedIOException;
import java.net.MalformedURLException;
import java.net.URL;
import java.security.cert.X509Certificate;

/** A file on the disc. Everything is at hand, so loading only checks that it exists. */
public class DSMCCObject extends File {
    public static final int FROM_CACHE = 1;
    public static final int FROM_CACHE_OR_STREAM = 2;
    public static final int FROM_STREAM_ONLY = 3;
    public static final int FORCED_STATIC_CACHING = 4;

    private boolean loaded;

    public DSMCCObject(String path) {
        super(path);
    }

    public DSMCCObject(String path, String name) {
        super(path, name);
    }

    public DSMCCObject(DSMCCObject dir, String name) {
        super(dir.getPath(), name);
    }

    public boolean isLoaded() {
        return loaded;
    }

    public boolean isStream() {
        return false;
    }

    public boolean isStreamEvent() {
        return false;
    }

    public boolean isObjectKindKnown() {
        return true;
    }

    public void synchronousLoad() throws InvalidFormatException, InterruptedIOException, MPEGDeliveryException,
            ServerDeliveryException, InvalidPathNameException, NotEntitledException, ServiceXFRException,
            InsufficientResourcesException {
        requireFile();
        loaded = true;
    }

    public void asynchronousLoad(AsynchronousLoadingEventListener listener) throws InvalidPathNameException {
        requireFile();
        loaded = true;
        listener.receiveEvent(new SuccessEvent(this));
    }

    public void loadDirectoryEntry(AsynchronousLoadingEventListener listener) throws InvalidPathNameException {
        requireFile();
        listener.receiveEvent(new SuccessEvent(this));
    }

    private void requireFile() throws InvalidPathNameException {
        if (!exists()) throw new InvalidPathNameException(getPath());
    }

    /** Loads finish before they return, so there is never one to abort. */
    public void abort() throws NothingToAbortException {
        throw new NothingToAbortException();
    }

    public void unload() throws NotLoadedException {
        if (!loaded) throw new NotLoadedException();
        loaded = false;
    }

    public static boolean prefetch(String path, byte priority) {
        return false;
    }

    public static boolean prefetch(DSMCCObject dir, String path, byte priority) {
        return false;
    }

    public URL getURL() {
        try {
            return new URL("file://" + getAbsolutePath());
        } catch (MalformedURLException e) {
            return null;
        }
    }

    public boolean equals(Object other) {
        return other instanceof DSMCCObject && super.equals(other);
    }

    /** Files on a disc never change. */
    public void addObjectChangeEventListener(ObjectChangeEventListener listener)
            throws InsufficientResourcesException {
    }

    public void removeObjectChangeEventListener(ObjectChangeEventListener listener) {
    }

    /** Every mode reads the disc. */
    public void setRetrievalMode(int mode) {
        if (mode < FROM_CACHE || mode > FORCED_STATIC_CACHING) throw new IllegalArgumentException("mode " + mode);
    }

    /** None: signatures on disc files are not read. */
    public X509Certificate[][] getSigners() {
        return new X509Certificate[0][];
    }

    public X509Certificate[][] getSigners(boolean knownRootOnly) {
        return getSigners();
    }
}
