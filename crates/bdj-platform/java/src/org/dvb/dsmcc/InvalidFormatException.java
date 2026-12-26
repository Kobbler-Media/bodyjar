package org.dvb.dsmcc;

public class InvalidFormatException extends DSMCCException {
    public InvalidFormatException() {
    }

    public InvalidFormatException(String reason) {
        super(reason);
    }
}
