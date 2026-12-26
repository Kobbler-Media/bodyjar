package org.dvb.application;

import java.util.EventObject;

public class AppStateChangeEvent extends EventObject {
    public AppStateChangeEvent(AppID appid, int fromState, int toState, Object source,
            boolean hasFailed) { super(source); }
    public AppID getAppID() { return null; }
    public int getFromState() { return 0; }
    public int getToState() { return 0; }
    public boolean hasFailed() { return false; }
}
