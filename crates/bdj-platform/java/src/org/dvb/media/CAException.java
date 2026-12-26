package org.dvb.media;

public class CAException extends java.io.IOException {
    public CAException() {
    }

    public CAException(String reason) {
        super(reason);
    }
}
