package org.dvb.application;

public class LanguageNotAvailableException extends Exception {
    public LanguageNotAvailableException() {
    }

    public LanguageNotAvailableException(String reason) {
        super(reason);
    }
}
