package org.bluray.media;

public class InvalidAngleException extends Exception {
    public InvalidAngleException() {
    }

    public InvalidAngleException(String reason) {
        super(reason);
    }
}
