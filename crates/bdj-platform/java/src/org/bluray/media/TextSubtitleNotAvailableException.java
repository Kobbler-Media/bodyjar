package org.bluray.media;

public class TextSubtitleNotAvailableException extends Exception {
    public TextSubtitleNotAvailableException() {
    }

    public TextSubtitleNotAvailableException(String reason) {
        super(reason);
    }
}
