package java.util;

/** The map entry the other entry classes build on. */
class KeyValue implements Map.Entry {
    final Object key;
    Object value;

    KeyValue(Object key, Object value) {
        this.key = key;
        this.value = value;
    }

    public Object getKey() {
        return key;
    }

    public Object getValue() {
        return value;
    }

    public Object setValue(Object newValue) {
        Object old = value;
        value = newValue;
        return old;
    }

    static boolean same(Object a, Object b) {
        return a == b || a != null && a.equals(b);
    }

    public boolean equals(Object o) {
        if (!(o instanceof Map.Entry)) {
            return false;
        }
        Map.Entry e = (Map.Entry) o;
        return same(key, e.getKey()) && same(value, e.getValue());
    }

    public int hashCode() {
        return (key == null ? 0 : key.hashCode()) ^ (value == null ? 0 : value.hashCode());
    }

    public String toString() {
        return key + "=" + value;
    }
}
