package java.util;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

/** An open-addressed table: a key sits at its identity hash or in the unbroken run of slots after it. */
public class IdentityHashMap extends AbstractMap implements Map, Serializable, Cloneable {
    private static final long serialVersionUID = 8188218128353913216L;
    private static final Object NULL = new Object();

    private transient Object[] keys = new Object[32];
    private transient Object[] values = new Object[32];
    private int size;
    private transient int modCount;

    public IdentityHashMap() {}

    public IdentityHashMap(int expectedMaxSize) {
        if (expectedMaxSize < 0) {
            throw new IllegalArgumentException("expectedMaxSize is negative: " + expectedMaxSize);
        }
    }

    public IdentityHashMap(Map m) {
        putAll(m);
    }

    private static int home(Object key, int slots) {
        int h = System.identityHashCode(key);
        return (h ^ h >>> 15) & slots - 1;
    }

    /** Where {@code key} is, or the free slot it would take. */
    private int slot(Object key) {
        int i = home(key, keys.length);
        while (keys[i] != null && keys[i] != key) {
            i = i + 1 & keys.length - 1;
        }
        return i;
    }

    private static Object mask(Object key) {
        return key == null ? NULL : key;
    }

    public int size() {
        return size;
    }

    public boolean containsKey(Object key) {
        return keys[slot(mask(key))] != null;
    }

    public boolean containsValue(Object value) {
        for (int i = 0; i < keys.length; i++) {
            if (keys[i] != null && values[i] == value) {
                return true;
            }
        }
        return false;
    }

    public Object get(Object key) {
        return values[slot(mask(key))];
    }

    public Object put(Object key, Object value) {
        Object k = mask(key);
        int i = slot(k);
        Object old = values[i];
        values[i] = value;
        if (keys[i] == null) {
            keys[i] = k;
            modCount++;
            if (++size > keys.length / 2) {
                grow();
            }
        }
        return old;
    }

    private void grow() {
        Object[] oldKeys = keys;
        Object[] oldValues = values;
        keys = new Object[oldKeys.length * 2];
        values = new Object[keys.length];
        for (int i = 0; i < oldKeys.length; i++) {
            if (oldKeys[i] != null) {
                int to = slot(oldKeys[i]);
                keys[to] = oldKeys[i];
                values[to] = oldValues[i];
            }
        }
    }

    public Object remove(Object key) {
        int hole = slot(mask(key));
        if (keys[hole] == null) {
            return null;
        }
        Object old = values[hole];
        int last = keys.length - 1;
        for (int i = hole + 1 & last; keys[i] != null; i = i + 1 & last) {
            // The entry may only move back into the hole if its home is not between the two.
            if ((i - home(keys[i], keys.length) & last) >= (i - hole & last)) {
                keys[hole] = keys[i];
                values[hole] = values[i];
                hole = i;
            }
        }
        keys[hole] = null;
        values[hole] = null;
        size--;
        modCount++;
        return old;
    }

    public void clear() {
        Arrays.fill(keys, null);
        Arrays.fill(values, null);
        size = 0;
        modCount++;
    }

    public Set keySet() {
        return new Keys();
    }

    public Collection values() {
        return new Values();
    }

    public Set entrySet() {
        return new Entries();
    }

    public boolean equals(Object o) {
        return o == this || o instanceof Map && entrySet().equals(((Map) o).entrySet());
    }

    public int hashCode() {
        return entrySet().hashCode();
    }

    public Object clone() {
        IdentityHashMap copy = (IdentityHashMap) super.clone();
        copy.keys = Arrays.copyOf(keys, keys.length);
        copy.values = Arrays.copyOf(values, values.length);
        return copy;
    }

    private void writeObject(ObjectOutputStream out) throws IOException {
        out.defaultWriteObject();
        for (Iterator it = entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            out.writeObject(e.getKey());
            out.writeObject(e.getValue());
        }
    }

    private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
        in.defaultReadObject();
        int n = size;
        size = 0;
        keys = new Object[32];
        values = new Object[32];
        for (; n > 0; n--) {
            Object key = in.readObject();
            put(key, in.readObject());
        }
    }

    private class Entry implements Map.Entry {
        private final Object key;

        Entry(Object key) {
            this.key = key;
        }

        public Object getKey() {
            return key;
        }

        public Object getValue() {
            return get(key);
        }

        public Object setValue(Object value) {
            return put(key, value);
        }

        public boolean equals(Object o) {
            return o instanceof Map.Entry
                    && key == ((Map.Entry) o).getKey()
                    && getValue() == ((Map.Entry) o).getValue();
        }

        public int hashCode() {
            return System.identityHashCode(key) ^ System.identityHashCode(getValue());
        }

        public String toString() {
            return key + "=" + getValue();
        }
    }

    private static final int KEYS = 0;
    private static final int VALUES = 1;
    private static final int ENTRIES = 2;

    /** Walks a copy of the keys, since a removal moves the entries behind it. */
    private class Walk implements Iterator {
        private final int part;
        private final Object[] visit = Arrays.copyOf(keys, keys.length);
        private int next = -1;
        private Object current;
        private int expected = modCount;

        Walk(int part) {
            this.part = part;
            advance();
        }

        private void advance() {
            do {
                next++;
            } while (next < visit.length && visit[next] == null);
        }

        private void checkUnchanged() {
            if (modCount != expected) {
                throw new ConcurrentModificationException();
            }
        }

        public boolean hasNext() {
            return next < visit.length;
        }

        public Object next() {
            if (!hasNext()) {
                throw new NoSuchElementException();
            }
            checkUnchanged();
            current = visit[next];
            advance();
            Object key = current == NULL ? null : current;
            return part == KEYS ? key : part == VALUES ? get(key) : new Entry(key);
        }

        public void remove() {
            if (current == null) {
                throw new IllegalStateException();
            }
            checkUnchanged();
            IdentityHashMap.this.remove(current == NULL ? null : current);
            current = null;
            expected = modCount;
        }
    }

    private class Keys extends AbstractSet {
        public int size() {
            return size;
        }

        public Iterator iterator() {
            return new Walk(KEYS);
        }

        public boolean contains(Object o) {
            return containsKey(o);
        }

        public boolean remove(Object o) {
            int before = size;
            IdentityHashMap.this.remove(o);
            return size != before;
        }

        public int hashCode() {
            int h = 0;
            for (Iterator it = iterator(); it.hasNext();) {
                h += System.identityHashCode(it.next());
            }
            return h;
        }
    }

    private class Values extends AbstractCollection {
        public int size() {
            return size;
        }

        public Iterator iterator() {
            return new Walk(VALUES);
        }

        public boolean contains(Object o) {
            return containsValue(o);
        }
    }

    private class Entries extends AbstractSet {
        public int size() {
            return size;
        }

        public Iterator iterator() {
            return new Walk(ENTRIES);
        }

        public boolean contains(Object o) {
            if (!(o instanceof Map.Entry)) {
                return false;
            }
            Map.Entry e = (Map.Entry) o;
            return containsKey(e.getKey()) && get(e.getKey()) == e.getValue();
        }

        public boolean remove(Object o) {
            if (!contains(o)) {
                return false;
            }
            IdentityHashMap.this.remove(((Map.Entry) o).getKey());
            return true;
        }
    }
}
