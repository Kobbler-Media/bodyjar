package org.bluray.vfs;

public class PreparingFailedException extends Exception {
    public PreparingFailedException() {
    }

    public PreparingFailedException(String reason) {
        super(reason);
    }
}
