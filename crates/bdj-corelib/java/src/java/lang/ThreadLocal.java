package java.lang;

import java.util.IdentityHashMap;
import java.util.Map;

/** Each thread carries its own values, so they go when it does. */
public class ThreadLocal {
    public ThreadLocal() {}

    protected Object initialValue() {
        return null;
    }

    Map values(Thread t) {
        return t.locals;
    }

    void setValues(Thread t, Map values) {
        t.locals = values;
    }

    public Object get() {
        Map values = values(Thread.currentThread());
        if (values != null) {
            Object value = values.get(this);
            if (value != null || values.containsKey(this)) {
                return value;
            }
        }
        Object initial = initialValue();
        set(initial);
        return initial;
    }

    public void set(Object value) {
        Thread t = Thread.currentThread();
        Map values = values(t);
        if (values == null) {
            values = new IdentityHashMap();
            setValues(t, values);
        }
        values.put(this, value);
    }

    public void remove() {
        Map values = values(Thread.currentThread());
        if (values != null) {
            values.remove(this);
        }
    }
}
