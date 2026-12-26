package org.dvb.dsmcc;

public class DSMCCException extends java.io.IOException {
    public DSMCCException() {
    }

    public DSMCCException(String reason) {
        super(reason);
    }
}
