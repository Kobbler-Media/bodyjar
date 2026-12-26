package org.dvb.dsmcc;

public class NotLoadedException extends DSMCCException {
    public NotLoadedException() {
    }

    public NotLoadedException(String reason) {
        super(reason);
    }
}
