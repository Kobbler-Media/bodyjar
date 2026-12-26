package org.bluray.media;

public class StreamNotAvailableException extends Exception {
    public StreamNotAvailableException() {
    }

    public StreamNotAvailableException(String reason) {
        super(reason);
    }
}
