package org.dvb.user;

import java.util.EventListener;

public interface UserPreferenceChangeListener extends EventListener {
    void receiveUserPreferenceChangeEvent(UserPreferenceChangeEvent userPreferenceChangeEvent);
}
