package java.lang;

import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.Map;

public class InheritableThreadLocal extends ThreadLocal {
    public InheritableThreadLocal() {}

    protected Object childValue(Object parentValue) {
        return parentValue;
    }

    Map values(Thread t) {
        return t.inheritableLocals;
    }

    void setValues(Thread t, Map values) {
        t.inheritableLocals = values;
    }

    static void inherit(Thread parent, Thread child) {
        if (parent.inheritableLocals == null) {
            return;
        }
        Map values = new IdentityHashMap();
        for (Iterator it = parent.inheritableLocals.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            values.put(e.getKey(), ((InheritableThreadLocal) e.getKey()).childValue(e.getValue()));
        }
        child.inheritableLocals = values;
    }
}
