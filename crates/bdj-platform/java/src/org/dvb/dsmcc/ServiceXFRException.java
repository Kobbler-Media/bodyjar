package org.dvb.dsmcc;

import org.davic.net.Locator;

public class ServiceXFRException extends DSMCCException {
    private final ServiceXFRReference reference;

    public ServiceXFRException(Locator locator, int carouselId, String pathName) {
        reference = new ServiceXFRReference(locator, carouselId, pathName);
    }

    public ServiceXFRException(byte[] address, String pathName) {
        reference = new ServiceXFRReference(address, pathName);
    }

    public ServiceXFRReference getServiceXFR() {
        return reference;
    }
}
