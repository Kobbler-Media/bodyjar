package org.dvb.dsmcc;

public class InvalidAddressException extends DSMCCException {
    public InvalidAddressException() {
    }

    public InvalidAddressException(String reason) {
        super(reason);
    }
}
