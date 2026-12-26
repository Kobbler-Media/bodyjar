package org.bluray.media;

public class InvalidPlayListException extends Exception {
    public InvalidPlayListException() {
    }

    public InvalidPlayListException(String reason) {
        super(reason);
    }
}
