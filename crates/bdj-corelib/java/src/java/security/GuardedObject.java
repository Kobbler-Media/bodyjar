package java.security;

import java.io.Serializable;

public class GuardedObject implements Serializable {
    private final Object object;
    private final Guard guard;

    public GuardedObject(Object object, Guard guard) {
        this.object = object;
        this.guard = guard;
    }

    public Object getObject() throws SecurityException {
        if (guard != null) {
            guard.checkGuard(object);
        }
        return object;
    }
}
