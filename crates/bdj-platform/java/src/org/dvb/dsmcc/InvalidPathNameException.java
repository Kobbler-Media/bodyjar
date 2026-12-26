package org.dvb.dsmcc;

public class InvalidPathNameException extends DSMCCException {
    public InvalidPathNameException() {
    }

    public InvalidPathNameException(String reason) {
        super(reason);
    }
}
