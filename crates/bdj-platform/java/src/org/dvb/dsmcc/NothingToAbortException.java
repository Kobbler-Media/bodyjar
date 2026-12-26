package org.dvb.dsmcc;

public class NothingToAbortException extends DSMCCException {
    public NothingToAbortException() {
    }

    public NothingToAbortException(String reason) {
        super(reason);
    }
}
