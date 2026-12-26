package java.util;

import java.io.Serializable;

/** The wrapper behind {@code Collections.synchronizedMap}. */
class LockedMap implements Map, Serializable {
    private final Map m;
    final Object mutex;

    LockedMap(Map m, Object mutex) {
        if (m == null) {
            throw new NullPointerException();
        }
        this.m = m;
        this.mutex = mutex == null ? this : mutex;
    }

    public int size() {
        synchronized (mutex) {
            return m.size();
        }
    }

    public boolean isEmpty() {
        synchronized (mutex) {
            return m.isEmpty();
        }
    }

    public boolean containsKey(Object key) {
        synchronized (mutex) {
            return m.containsKey(key);
        }
    }

    public boolean containsValue(Object value) {
        synchronized (mutex) {
            return m.containsValue(value);
        }
    }

    public Object get(Object key) {
        synchronized (mutex) {
            return m.get(key);
        }
    }

    public Object put(Object key, Object value) {
        synchronized (mutex) {
            return m.put(key, value);
        }
    }

    public Object remove(Object key) {
        synchronized (mutex) {
            return m.remove(key);
        }
    }

    public void putAll(Map other) {
        synchronized (mutex) {
            m.putAll(other);
        }
    }

    public void clear() {
        synchronized (mutex) {
            m.clear();
        }
    }

    public Set keySet() {
        synchronized (mutex) {
            return new Locked.SetView(m.keySet(), mutex);
        }
    }

    public Set entrySet() {
        synchronized (mutex) {
            return new Locked.SetView(m.entrySet(), mutex);
        }
    }

    public Collection values() {
        synchronized (mutex) {
            return new Locked.Items(m.values(), mutex);
        }
    }

    public boolean equals(Object o) {
        synchronized (mutex) {
            return o == this || m.equals(o);
        }
    }

    public int hashCode() {
        synchronized (mutex) {
            return m.hashCode();
        }
    }

    public String toString() {
        synchronized (mutex) {
            return String.valueOf(m);
        }
    }

    static class Sorted extends LockedMap implements SortedMap {
        private final SortedMap m;

        Sorted(SortedMap m, Object mutex) {
            super(m, mutex);
            this.m = m;
        }

        public Comparator comparator() {
            synchronized (mutex) {
                return m.comparator();
            }
        }

        public SortedMap subMap(Object from, Object to) {
            synchronized (mutex) {
                return new Sorted(m.subMap(from, to), mutex);
            }
        }

        public SortedMap headMap(Object to) {
            synchronized (mutex) {
                return new Sorted(m.headMap(to), mutex);
            }
        }

        public SortedMap tailMap(Object from) {
            synchronized (mutex) {
                return new Sorted(m.tailMap(from), mutex);
            }
        }

        public Object firstKey() {
            synchronized (mutex) {
                return m.firstKey();
            }
        }

        public Object lastKey() {
            synchronized (mutex) {
                return m.lastKey();
            }
        }
    }
}
