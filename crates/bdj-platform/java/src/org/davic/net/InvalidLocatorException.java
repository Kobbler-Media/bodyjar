package org.davic.net;

public class InvalidLocatorException extends Exception {
    public InvalidLocatorException() {
    }

    public InvalidLocatorException(String reason) {
        super(reason);
    }
}
