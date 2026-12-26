package java.util;

import java.lang.ref.ReferenceQueue;
import java.lang.ref.WeakReference;

public class WeakHashMap extends AbstractMap implements Map {
    private static final Object NULL = new Object();

    private final Map entries = new HashMap();
    private final ReferenceQueue collected = new ReferenceQueue();

    /** Equal to itself, and to a {@link Probe} for its key. */
    private static class Key extends WeakReference {
        private final int hash;

        Key(Object key, ReferenceQueue q) {
            super(key, q);
            hash = key.hashCode();
        }

        public int hashCode() {
            return hash;
        }

        public boolean equals(Object o) {
            return o == this || o instanceof Probe && o.equals(this);
        }
    }

    private static class Probe {
        private final Object key;

        Probe(Object key) {
            this.key = key == null ? NULL : key;
        }

        public int hashCode() {
            return key.hashCode();
        }

        public boolean equals(Object o) {
            return o instanceof Key && key.equals(((Key) o).get());
        }
    }

    /** The key is only held while the entry itself is. */
    private class Entry extends KeyValue {
        Entry(Object key, Object value) {
            super(key, value);
        }

        public Object setValue(Object v) {
            put(key, v);
            return super.setValue(v);
        }
    }

    public WeakHashMap() {}

    public WeakHashMap(int initialCapacity) {
        HashMapExt.checkSizing(initialCapacity, 0.75f);
    }

    public WeakHashMap(int initialCapacity, float loadFactor) {
        HashMapExt.checkSizing(initialCapacity, loadFactor);
    }

    public WeakHashMap(Map m) {
        putAll(m);
    }

    private Map live() {
        for (Object key = collected.poll(); key != null; key = collected.poll()) {
            entries.remove(key);
        }
        return entries;
    }

    public int size() {
        return live().size();
    }

    public boolean containsKey(Object key) {
        return live().containsKey(new Probe(key));
    }

    public Object get(Object key) {
        return live().get(new Probe(key));
    }

    public Object put(Object key, Object value) {
        Probe probe = new Probe(key);
        Map m = live();
        // The table keeps the key it has, so an entry already there is only given the value.
        return m.put(m.containsKey(probe) ? (Object) probe : new Key(probe.key, collected), value);
    }

    public Object remove(Object key) {
        return live().remove(new Probe(key));
    }

    public void clear() {
        entries.clear();
    }

    public Set entrySet() {
        return new Entries();
    }

    private class Entries extends AbstractSet {
        public int size() {
            return WeakHashMap.this.size();
        }

        public Iterator iterator() {
            return new Walk();
        }

        public boolean contains(Object o) {
            if (!(o instanceof Map.Entry)) {
                return false;
            }
            Map.Entry e = (Map.Entry) o;
            return containsKey(e.getKey()) && KeyValue.same(get(e.getKey()), e.getValue());
        }

        public boolean remove(Object o) {
            if (!contains(o)) {
                return false;
            }
            WeakHashMap.this.remove(((Map.Entry) o).getKey());
            return true;
        }

        public void clear() {
            entries.clear();
        }
    }

    /** Holds the next key so that it cannot go between hasNext and next. */
    private class Walk implements Iterator {
        private final Object[] keys = live().keySet().toArray();
        private int at;
        private Entry next;
        private Entry current;

        public boolean hasNext() {
            while (next == null && at < keys.length) {
                Object weak = keys[at++];
                Object key = ((Key) weak).get();
                if (key != null && entries.containsKey(weak)) {
                    next = new Entry(key == NULL ? null : key, entries.get(weak));
                }
            }
            return next != null;
        }

        public Object next() {
            if (!hasNext()) {
                throw new NoSuchElementException();
            }
            current = next;
            next = null;
            return current;
        }

        public void remove() {
            if (current == null) {
                throw new IllegalStateException();
            }
            WeakHashMap.this.remove(current.key);
            current = null;
        }
    }
}
