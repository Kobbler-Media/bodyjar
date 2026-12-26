package java.util;

public abstract class AbstractMap implements Map {
    protected AbstractMap() {}

    public abstract Set entrySet();

    public int size() {
        return entrySet().size();
    }

    public boolean isEmpty() {
        return size() == 0;
    }

    private Map.Entry find(Object key) {
        for (Iterator it = entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            if (key == null ? e.getKey() == null : key.equals(e.getKey())) {
                return e;
            }
        }
        return null;
    }

    public boolean containsValue(Object value) {
        return values().contains(value);
    }

    public boolean containsKey(Object key) {
        return find(key) != null;
    }

    public Object get(Object key) {
        Map.Entry e = find(key);
        return e == null ? null : e.getValue();
    }

    public Object put(Object key, Object value) {
        throw new UnsupportedOperationException();
    }

    public Object remove(Object key) {
        Map.Entry e = find(key);
        if (e == null) {
            return null;
        }
        Object old = e.getValue();
        entrySet().remove(e);
        return old;
    }

    public void putAll(Map m) {
        MapViews.putAll(this, m);
    }

    public void clear() {
        entrySet().clear();
    }

    public Set keySet() {
        return new MapViews.Keys(this);
    }

    public Collection values() {
        return new MapViews.Values(this);
    }

    public boolean equals(Object o) {
        return MapViews.equal(this, o);
    }

    public int hashCode() {
        return entrySet().hashCode();
    }

    public String toString() {
        return MapViews.toString(this);
    }

    protected Object clone() {
        return super.clone();
    }
}
