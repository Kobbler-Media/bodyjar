package org.dvb.dsmcc;

public class InsufficientResourcesException extends DSMCCException {
    public InsufficientResourcesException() {
    }

    public InsufficientResourcesException(String reason) {
        super(reason);
    }
}
