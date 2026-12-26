package org.dvb.event;

import java.util.EventObject;

// Compile-time stub; the platform supplies the real class.
public class UserEvent extends EventObject {
    public static final int UEF_KEY_EVENT = 1;

    public UserEvent(Object source) { super(source); }

    public UserEvent(Object source, int family, int type, int code, int modifiers, long when) { super(source); }

    public int getFamily() { return 0; }
    public int getType() { return 0; }
    public int getCode() { return 0; }
    public char getKeyChar() { return 0; }
    public int getModifiers() { return 0; }
    public boolean isShiftDown() { return false; }
    public boolean isControlDown() { return false; }
    public boolean isMetaDown() { return false; }
    public boolean isAltDown() { return false; }
    public long getWhen() { return 0L; }
}
