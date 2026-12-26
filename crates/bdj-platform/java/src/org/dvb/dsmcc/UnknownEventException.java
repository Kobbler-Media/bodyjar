package org.dvb.dsmcc;

public class UnknownEventException extends DSMCCException {
    public UnknownEventException() {
    }

    public UnknownEventException(String reason) {
        super(reason);
    }
}
