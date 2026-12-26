package org.dvb.event;

import org.davic.resources.ResourceClient;
import org.davic.resources.ResourceStatusListener;

public class EventManager {
    public static EventManager getInstance() { return null; }
    public void addUserEventListener(UserEventListener listener, UserEventRepository repos) { }
    public boolean addUserEventListener(UserEventListener listener, ResourceClient client,
            UserEventRepository repos) { return false; }
    public void removeUserEventListener(UserEventListener listener) { }
    public boolean addExclusiveAccessToAWTEvent(ResourceClient client,
            UserEventRepository repos) { return false; }
    public void removeExclusiveAccessToAWTEvent(ResourceClient client) { }
    public void addResourceStatusEventListener(ResourceStatusListener listener) { }
    public void removeResourceStatusEventListener(ResourceStatusListener listener) { }
    public boolean receiveKeyEventN(int type, int modifiers, int keyCode) { return false; }
}
