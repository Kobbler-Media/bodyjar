package org.davic.media;

public class NotAuthorizedException extends java.io.IOException {
    public NotAuthorizedException() {
    }

    public NotAuthorizedException(String reason) {
        super(reason);
    }
}
