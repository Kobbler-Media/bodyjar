package java.util;

import java.io.Serializable;

/** The unmodifiable views behind {@code Collections.unmodifiableX} and its constant collections. */
final class ReadOnly {
    private ReadOnly() {}

    private static UnsupportedOperationException refused() {
        return new UnsupportedOperationException();
    }

    static class Items implements Collection, Serializable {
        final Collection c;

        Items(Collection c) {
            if (c == null) {
                throw new NullPointerException();
            }
            this.c = c;
        }

        public int size() {
            return c.size();
        }

        public boolean isEmpty() {
            return c.isEmpty();
        }

        public boolean contains(Object o) {
            return c.contains(o);
        }

        public boolean containsAll(Collection other) {
            return c.containsAll(other);
        }

        public Object[] toArray() {
            return c.toArray();
        }

        public Object[] toArray(Object[] a) {
            return c.toArray(a);
        }

        public String toString() {
            return String.valueOf(c);
        }

        public Iterator iterator() {
            return new Cursor(c.iterator());
        }

        public boolean add(Object o) {
            throw refused();
        }

        public boolean remove(Object o) {
            throw refused();
        }

        public boolean addAll(Collection other) {
            throw refused();
        }

        public boolean removeAll(Collection other) {
            throw refused();
        }

        public boolean retainAll(Collection other) {
            throw refused();
        }

        public void clear() {
            throw refused();
        }
    }

    static class SetView extends Items implements Set {
        SetView(Set s) {
            super(s);
        }

        public boolean equals(Object o) {
            return o == this || c.equals(o);
        }

        public int hashCode() {
            return c.hashCode();
        }
    }

    static class ListView extends Items implements List {
        private final List list;

        ListView(List list) {
            super(list);
            this.list = list;
        }

        public boolean equals(Object o) {
            return o == this || list.equals(o);
        }

        public int hashCode() {
            return list.hashCode();
        }

        public Object get(int index) {
            return list.get(index);
        }

        public int indexOf(Object o) {
            return list.indexOf(o);
        }

        public int lastIndexOf(Object o) {
            return list.lastIndexOf(o);
        }

        public ListIterator listIterator() {
            return listIterator(0);
        }

        public ListIterator listIterator(int index) {
            return new ListCursor(list.listIterator(index));
        }

        public List subList(int fromIndex, int toIndex) {
            return new ListView(list.subList(fromIndex, toIndex));
        }

        public Object set(int index, Object element) {
            throw refused();
        }

        public void add(int index, Object element) {
            throw refused();
        }

        public Object remove(int index) {
            throw refused();
        }

        public boolean addAll(int index, Collection other) {
            throw refused();
        }
    }

    static class MapView implements Map, Serializable {
        private final Map m;

        MapView(Map m) {
            if (m == null) {
                throw new NullPointerException();
            }
            this.m = m;
        }

        public int size() {
            return m.size();
        }

        public boolean isEmpty() {
            return m.isEmpty();
        }

        public boolean containsKey(Object key) {
            return m.containsKey(key);
        }

        public boolean containsValue(Object value) {
            return m.containsValue(value);
        }

        public Object get(Object key) {
            return m.get(key);
        }

        public Object put(Object key, Object value) {
            throw refused();
        }

        public Object remove(Object key) {
            throw refused();
        }

        public void putAll(Map other) {
            throw refused();
        }

        public void clear() {
            throw refused();
        }

        public Set keySet() {
            return new SetView(m.keySet());
        }

        public Collection values() {
            return new Items(m.values());
        }

        public Set entrySet() {
            return new EntrySetView(m.entrySet());
        }

        public boolean equals(Object o) {
            return o == this || m.equals(o);
        }

        public int hashCode() {
            return m.hashCode();
        }

        public String toString() {
            return String.valueOf(m);
        }
    }

    private static class EntrySetView extends SetView {
        EntrySetView(Set entries) {
            super(entries);
        }

        public Iterator iterator() {
            return new Cursor(c.iterator()) {
                public Object next() {
                    return new EntryView((Map.Entry) super.next());
                }
            };
        }

        public Object[] toArray() {
            Object[] out = c.toArray();
            wrap(out, out.length);
            return out;
        }

        public Object[] toArray(Object[] a) {
            Object[] out = c.toArray(a);
            wrap(out, size());
            return out;
        }

        private static void wrap(Object[] entries, int count) {
            for (int i = 0; i < count; i++) {
                entries[i] = new EntryView((Map.Entry) entries[i]);
            }
        }
    }

    private static class EntryView implements Map.Entry {
        private final Map.Entry e;

        EntryView(Map.Entry e) {
            this.e = e;
        }

        public Object getKey() {
            return e.getKey();
        }

        public Object getValue() {
            return e.getValue();
        }

        public Object setValue(Object value) {
            throw refused();
        }

        public boolean equals(Object o) {
            return e.equals(o);
        }

        public int hashCode() {
            return e.hashCode();
        }

        public String toString() {
            return String.valueOf(e);
        }
    }

    private static class Cursor implements Iterator {
        private final Iterator it;

        Cursor(Iterator it) {
            this.it = it;
        }

        public boolean hasNext() {
            return it.hasNext();
        }

        public Object next() {
            return it.next();
        }

        public void remove() {
            throw refused();
        }
    }

    private static class ListCursor extends Cursor implements ListIterator {
        private final ListIterator it;

        ListCursor(ListIterator it) {
            super(it);
            this.it = it;
        }

        public boolean hasPrevious() {
            return it.hasPrevious();
        }

        public Object previous() {
            return it.previous();
        }

        public int nextIndex() {
            return it.nextIndex();
        }

        public int previousIndex() {
            return it.previousIndex();
        }

        public void set(Object o) {
            throw refused();
        }

        public void add(Object o) {
            throw refused();
        }
    }
}
