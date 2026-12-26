package org.bluray.media;

public class SubtitleStyleNotAvailableException extends Exception {
    public SubtitleStyleNotAvailableException() {
    }

    public SubtitleStyleNotAvailableException(String reason) {
        super(reason);
    }
}
