package org.dvb.user;

public class UnsupportedPreferenceException extends Exception {
    public UnsupportedPreferenceException() {
    }

    public UnsupportedPreferenceException(String reason) {
        super(reason);
    }
}
