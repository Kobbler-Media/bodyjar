package org.dvb.dsmcc;

public class NotEntitledException extends DSMCCException {
    public NotEntitledException() {
    }

    public NotEntitledException(String reason) {
        super(reason);
    }
}
