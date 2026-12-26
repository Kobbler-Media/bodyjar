package org.dvb.dsmcc;

import java.io.Serializable;
import org.davic.net.Locator;

public class ServiceXFRReference implements Serializable {
    private final Locator locator;
    private final int carouselId;
    private final String pathName;
    private final byte[] address;

    public ServiceXFRReference(Locator locator, int carouselId, String pathName) {
        this.locator = locator;
        this.carouselId = carouselId;
        this.pathName = pathName;
        this.address = null;
    }

    public ServiceXFRReference(byte[] address, String pathName) {
        this.locator = null;
        this.carouselId = -1;
        this.pathName = pathName;
        this.address = address;
    }

    public Locator getLocator() {
        return locator;
    }

    public int getCarouselId() {
        return carouselId;
    }

    public String getPathName() {
        return pathName;
    }

    public byte[] getNSAPAddress() {
        return address;
    }
}
