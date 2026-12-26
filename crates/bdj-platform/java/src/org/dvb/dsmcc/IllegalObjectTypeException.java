package org.dvb.dsmcc;

public class IllegalObjectTypeException extends DSMCCException {
    public IllegalObjectTypeException() {
    }

    public IllegalObjectTypeException(String reason) {
        super(reason);
    }
}
