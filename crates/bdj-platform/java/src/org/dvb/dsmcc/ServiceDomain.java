package org.dvb.dsmcc;

import java.io.FileNotFoundException;
import java.io.InterruptedIOException;
import java.net.URL;
import org.bluray.net.BDLocator;
import org.davic.net.InvalidLocatorException;
import org.davic.net.Locator;

/** A jar on the disc seen as a file system; there are no broadcast carousels. */
public class ServiceDomain {
    private DSMCCObject mountPoint;
    private Locator locator;

    public ServiceDomain() {
    }

    public void attach(Locator service, int carouselId)
            throws ServiceXFRException, InterruptedIOException, MPEGDeliveryException {
        throw new MPEGDeliveryException("no broadcast");
    }

    public void attach(byte[] address)
            throws DSMCCException, InterruptedIOException, InvalidAddressException, MPEGDeliveryException {
        throw new InvalidAddressException("no broadcast");
    }

    public void attach(Locator locator) throws DSMCCException, InterruptedIOException, MPEGDeliveryException {
        String path = jarPath(locator);
        if (path == null) throw new DSMCCException("not a jar locator: " + locator);
        DSMCCObject root = new DSMCCObject(path);
        if (!root.isDirectory()) throw new DSMCCException("no jar " + path);
        this.mountPoint = root;
        this.locator = locator;
    }

    private static String jarPath(Locator locator) {
        if (!(locator instanceof BDLocator) || !((BDLocator) locator).isJarFileItem()) return null;
        String number = String.valueOf(100000 + ((BDLocator) locator).getJarFileId()).substring(1);
        return "/BDMV/JAR/" + number + ".jar!";
    }

    public void detach() throws NotLoadedException {
        if (mountPoint == null) throw new NotLoadedException();
        mountPoint = null;
        locator = null;
    }

    public byte[] getNSAPAddress() throws NotLoadedException {
        throw new NotLoadedException("no broadcast");
    }

    public static URL getURL(Locator locator)
            throws NotLoadedException, InvalidLocatorException, FileNotFoundException {
        String path = jarPath(locator);
        if (path == null) throw new InvalidLocatorException("not a jar locator: " + locator);
        if (!new DSMCCObject(path).isDirectory()) throw new NotLoadedException(path);
        String name = ((BDLocator) locator).getPathSegments();
        DSMCCObject file = name == null ? new DSMCCObject(path) : new DSMCCObject(path, name);
        if (!file.exists()) throw new FileNotFoundException(file.getPath());
        return file.getURL();
    }

    public DSMCCObject getMountPoint() {
        return mountPoint;
    }

    public boolean isNetworkConnectionAvailable() {
        return false;
    }

    public boolean isAttached() {
        return mountPoint != null;
    }

    public Locator getLocator() {
        return locator;
    }
}
