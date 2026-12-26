package java.util;

/** The Hashtable members that need no native support; the class delegates to these. */
final class HashtableExt {
    private HashtableExt() {}

    // The sizing arguments are hints: the table always starts at its default size.
    static void init(Hashtable self, int initialCapacity) {
        init(self, initialCapacity, 0.75f);
    }

    static void init(Hashtable self, int initialCapacity, float loadFactor) {
        if (initialCapacity < 0) {
            throw new IllegalArgumentException("Illegal Capacity: " + initialCapacity);
        }
        if (loadFactor <= 0 || Float.isNaN(loadFactor)) {
            throw new IllegalArgumentException("Illegal Load: " + loadFactor);
        }
        reset(self);
    }

    static void init(Hashtable self, Map m) {
        reset(self);
        MapViews.putAll(self, m);
    }

    static native void reset(Hashtable self);

    static void putAll(Hashtable self, Map m) {
        MapViews.putAll(self, m);
    }

    static Object clone(Hashtable self) {
        Hashtable copy = (Hashtable) Shallow.copy(self);
        reset(copy);
        putAll(copy, self);
        return copy;
    }

    static Set entrySet(Hashtable self) {
        return new Entries(self);
    }

    static Set keySet(Hashtable self) {
        return new MapViews.Keys(self);
    }

    static Collection values(final Hashtable self) {
        return new MapViews.Values(self) {
            /** Refuses null, as the table does. */
            public boolean contains(Object o) {
                return self.containsValue(o);
            }
        };
    }

    static boolean equals(Hashtable self, Object o) {
        return MapViews.equal(self, o);
    }

    static int hashCode(Hashtable self) {
        return entrySet(self).hashCode();
    }

    static String toString(Hashtable self) {
        return MapViews.toString(self);
    }

    private static class Entries extends AbstractSet {
        private final Hashtable table;

        Entries(Hashtable table) {
            this.table = table;
        }

        public int size() {
            return table.size();
        }

        public Iterator iterator() {
            // Of an empty table it stays empty, whatever is put later.
            return table.isEmpty() ? Collections.EMPTY_LIST.iterator() : new EntryIterator(table);
        }

        public boolean contains(Object o) {
            if (!(o instanceof Map.Entry)) {
                return false;
            }
            Map.Entry e = (Map.Entry) o;
            Object value = table.get(e.getKey());
            return value != null && value.equals(e.getValue());
        }

        public boolean remove(Object o) {
            return contains(o) && table.remove(((Map.Entry) o).getKey()) != null;
        }

        public void clear() {
            table.clear();
        }
    }

    private static class EntryIterator implements Iterator {
        private final Hashtable table;
        private final Enumeration keys;
        private Object current;
        private int expected;

        EntryIterator(Hashtable table) {
            this.table = table;
            keys = table.keys();
            expected = table.modCount;
        }

        private void checkUnchanged() {
            if (table.modCount != expected) {
                throw new ConcurrentModificationException();
            }
        }

        public boolean hasNext() {
            return keys.hasMoreElements();
        }

        public Object next() {
            checkUnchanged();
            current = keys.nextElement();
            return new Entry(table, current);
        }

        public void remove() {
            if (current == null) {
                throw new IllegalStateException();
            }
            checkUnchanged();
            table.remove(current);
            current = null;
            expected = table.modCount;
        }
    }

    private static class Entry extends KeyValue {
        private final Hashtable table;

        Entry(Hashtable table, Object key) {
            super(key, table.get(key));
            this.table = table;
        }

        public Object setValue(Object v) {
            if (v == null) {
                throw new NullPointerException();
            }
            table.put(key, v);
            return super.setValue(v);
        }
    }

    /** The table grows by itself. */
    static void rehash(Hashtable self) {}
}
