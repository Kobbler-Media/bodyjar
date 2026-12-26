package org.dvb.application;

import java.util.EventListener;

public interface AppStateChangeEventListener extends EventListener {
    void stateChange(AppStateChangeEvent e);
}
