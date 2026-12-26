package java.util;

import java.io.Serializable;

/** The wrappers behind {@code Collections.synchronizedCollection}, {@code List} and {@code Set}. */
final class Locked {
    private Locked() {}

    static class Items implements Collection, Serializable {
        final Collection c;
        final Object mutex;

        Items(Collection c, Object mutex) {
            if (c == null) {
                throw new NullPointerException();
            }
            this.c = c;
            this.mutex = mutex == null ? this : mutex;
        }

        public int size() {
            synchronized (mutex) {
                return c.size();
            }
        }

        public boolean isEmpty() {
            synchronized (mutex) {
                return c.isEmpty();
            }
        }

        public boolean contains(Object o) {
            synchronized (mutex) {
                return c.contains(o);
            }
        }

        public Object[] toArray() {
            synchronized (mutex) {
                return c.toArray();
            }
        }

        public Object[] toArray(Object[] a) {
            synchronized (mutex) {
                return c.toArray(a);
            }
        }

        /** Callers hold the lock while iterating, as the JDK documents. */
        public Iterator iterator() {
            return c.iterator();
        }

        public boolean add(Object o) {
            synchronized (mutex) {
                return c.add(o);
            }
        }

        public boolean remove(Object o) {
            synchronized (mutex) {
                return c.remove(o);
            }
        }

        public boolean containsAll(Collection other) {
            synchronized (mutex) {
                return c.containsAll(other);
            }
        }

        public boolean addAll(Collection other) {
            synchronized (mutex) {
                return c.addAll(other);
            }
        }

        public boolean removeAll(Collection other) {
            synchronized (mutex) {
                return c.removeAll(other);
            }
        }

        public boolean retainAll(Collection other) {
            synchronized (mutex) {
                return c.retainAll(other);
            }
        }

        public void clear() {
            synchronized (mutex) {
                c.clear();
            }
        }

        public String toString() {
            synchronized (mutex) {
                return String.valueOf(c);
            }
        }
    }

    static class SetView extends Items implements Set {
        SetView(Set s, Object mutex) {
            super(s, mutex);
        }

        public boolean equals(Object o) {
            synchronized (mutex) {
                return o == this || c.equals(o);
            }
        }

        public int hashCode() {
            synchronized (mutex) {
                return c.hashCode();
            }
        }
    }

    static class SortedSetView extends SetView implements SortedSet {
        private final SortedSet s;

        SortedSetView(SortedSet s, Object mutex) {
            super(s, mutex);
            this.s = s;
        }

        public Comparator comparator() {
            synchronized (mutex) {
                return s.comparator();
            }
        }

        public SortedSet subSet(Object from, Object to) {
            synchronized (mutex) {
                return new SortedSetView(s.subSet(from, to), mutex);
            }
        }

        public SortedSet headSet(Object to) {
            synchronized (mutex) {
                return new SortedSetView(s.headSet(to), mutex);
            }
        }

        public SortedSet tailSet(Object from) {
            synchronized (mutex) {
                return new SortedSetView(s.tailSet(from), mutex);
            }
        }

        public Object first() {
            synchronized (mutex) {
                return s.first();
            }
        }

        public Object last() {
            synchronized (mutex) {
                return s.last();
            }
        }
    }

    static class ListView extends Items implements List {
        private final List list;

        ListView(List list, Object mutex) {
            super(list, mutex);
            this.list = list;
        }

        public boolean equals(Object o) {
            synchronized (mutex) {
                return o == this || list.equals(o);
            }
        }

        public int hashCode() {
            synchronized (mutex) {
                return list.hashCode();
            }
        }

        public Object get(int index) {
            synchronized (mutex) {
                return list.get(index);
            }
        }

        public Object set(int index, Object element) {
            synchronized (mutex) {
                return list.set(index, element);
            }
        }

        public void add(int index, Object element) {
            synchronized (mutex) {
                list.add(index, element);
            }
        }

        public Object remove(int index) {
            synchronized (mutex) {
                return list.remove(index);
            }
        }

        public int indexOf(Object o) {
            synchronized (mutex) {
                return list.indexOf(o);
            }
        }

        public int lastIndexOf(Object o) {
            synchronized (mutex) {
                return list.lastIndexOf(o);
            }
        }

        public boolean addAll(int index, Collection other) {
            synchronized (mutex) {
                return list.addAll(index, other);
            }
        }

        public ListIterator listIterator() {
            return list.listIterator();
        }

        public ListIterator listIterator(int index) {
            return list.listIterator(index);
        }

        public List subList(int fromIndex, int toIndex) {
            synchronized (mutex) {
                return new ListView(list.subList(fromIndex, toIndex), mutex);
            }
        }
    }
}
