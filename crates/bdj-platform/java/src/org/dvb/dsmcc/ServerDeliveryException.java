package org.dvb.dsmcc;

public class ServerDeliveryException extends DSMCCException {
    public ServerDeliveryException() {
    }

    public ServerDeliveryException(String reason) {
        super(reason);
    }
}
