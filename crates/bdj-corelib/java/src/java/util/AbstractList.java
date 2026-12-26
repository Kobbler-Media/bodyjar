package java.util;

public abstract class AbstractList extends AbstractCollection implements List {
    protected transient int modCount;

    protected AbstractList() {}

    public abstract Object get(int index);

    public boolean add(Object o) {
        add(size(), o);
        return true;
    }

    public void add(int index, Object element) {
        throw new UnsupportedOperationException();
    }

    public Object set(int index, Object element) {
        throw new UnsupportedOperationException();
    }

    public Object remove(int index) {
        throw new UnsupportedOperationException();
    }

    public int indexOf(Object o) {
        for (ListIterator it = listIterator(); it.hasNext();) {
            Object e = it.next();
            if (o == null ? e == null : o.equals(e)) {
                return it.previousIndex();
            }
        }
        return -1;
    }

    public int lastIndexOf(Object o) {
        for (ListIterator it = listIterator(size()); it.hasPrevious();) {
            Object e = it.previous();
            if (o == null ? e == null : o.equals(e)) {
                return it.nextIndex();
            }
        }
        return -1;
    }

    public void clear() {
        removeRange(0, size());
    }

    public boolean addAll(int index, Collection c) {
        checkPosition(index, size());
        Object[] added = c.toArray();
        for (int i = 0; i < added.length; i++) {
            add(index + i, added[i]);
        }
        return added.length > 0;
    }

    protected void removeRange(int fromIndex, int toIndex) {
        ListIterator it = listIterator(fromIndex);
        for (int i = fromIndex; i < toIndex; i++) {
            it.next();
            it.remove();
        }
    }

    static void checkPosition(int index, int size) {
        if (index < 0 || index > size) {
            throw new IndexOutOfBoundsException("Index: " + index + ", Size: " + size);
        }
    }

    public Iterator iterator() {
        return new Itr(0);
    }

    public ListIterator listIterator() {
        return listIterator(0);
    }

    public ListIterator listIterator(int index) {
        checkPosition(index, size());
        return new Itr(index);
    }

    public List subList(int fromIndex, int toIndex) {
        if (fromIndex < 0) {
            throw new IndexOutOfBoundsException("fromIndex = " + fromIndex);
        }
        if (toIndex > size()) {
            throw new IndexOutOfBoundsException("toIndex = " + toIndex);
        }
        if (fromIndex > toIndex) {
            throw new IllegalArgumentException("fromIndex(" + fromIndex + ") > toIndex(" + toIndex + ")");
        }
        return new SubList(this, fromIndex, toIndex);
    }

    public boolean equals(Object o) {
        if (o == this) {
            return true;
        }
        if (!(o instanceof List)) {
            return false;
        }
        Iterator a = iterator();
        Iterator b = ((List) o).iterator();
        while (a.hasNext() && b.hasNext()) {
            Object x = a.next();
            Object y = b.next();
            if (!(x == null ? y == null : x.equals(y))) {
                return false;
            }
        }
        return !a.hasNext() && !b.hasNext();
    }

    public int hashCode() {
        int h = 1;
        for (Iterator it = iterator(); it.hasNext();) {
            Object e = it.next();
            h = 31 * h + (e == null ? 0 : e.hashCode());
        }
        return h;
    }

    private class Itr implements ListIterator {
        private int cursor;
        private int last = -1;
        private int expected = modCount;

        Itr(int index) {
            cursor = index;
        }

        private void checkUnchanged() {
            if (modCount != expected) {
                throw new ConcurrentModificationException();
            }
        }

        private void checkCurrent() {
            if (last < 0) {
                throw new IllegalStateException();
            }
            checkUnchanged();
        }

        public boolean hasNext() {
            return cursor != size();
        }

        public boolean hasPrevious() {
            return cursor != 0;
        }

        public int nextIndex() {
            return cursor;
        }

        public int previousIndex() {
            return cursor - 1;
        }

        private Object at(int index) {
            checkUnchanged();
            try {
                Object e = get(index);
                last = index;
                return e;
            } catch (IndexOutOfBoundsException e) {
                checkUnchanged();
                throw new NoSuchElementException();
            }
        }

        public Object next() {
            Object e = at(cursor);
            cursor = last + 1;
            return e;
        }

        public Object previous() {
            Object e = at(cursor - 1);
            cursor = last;
            return e;
        }

        public void remove() {
            checkCurrent();
            try {
                AbstractList.this.remove(last);
            } catch (IndexOutOfBoundsException e) {
                throw new ConcurrentModificationException();
            }
            if (last < cursor) {
                cursor--;
            }
            last = -1;
            expected = modCount;
        }

        public void set(Object o) {
            checkCurrent();
            AbstractList.this.set(last, o);
            expected = modCount;
        }

        public void add(Object o) {
            checkUnchanged();
            AbstractList.this.add(cursor++, o);
            last = -1;
            expected = modCount;
        }
    }

    private static class SubList extends AbstractList {
        private final AbstractList parent;
        private final int offset;
        private int size;

        SubList(AbstractList parent, int from, int to) {
            this.parent = parent;
            offset = from;
            size = to - from;
            modCount = parent.modCount;
        }

        private void checkUnchanged() {
            if (modCount != parent.modCount) {
                throw new ConcurrentModificationException();
            }
        }

        private void checkElement(int index) {
            if (index < 0 || index >= size) {
                throw new IndexOutOfBoundsException("Index: " + index + ", Size: " + size);
            }
            checkUnchanged();
        }

        private void resized(int by) {
            size += by;
            modCount = parent.modCount;
        }

        public int size() {
            checkUnchanged();
            return size;
        }

        public Object get(int index) {
            checkElement(index);
            return parent.get(offset + index);
        }

        public Object set(int index, Object element) {
            checkElement(index);
            return parent.set(offset + index, element);
        }

        public void add(int index, Object element) {
            checkPosition(index, size);
            checkUnchanged();
            parent.add(offset + index, element);
            resized(1);
        }

        public Object remove(int index) {
            checkElement(index);
            Object old = parent.remove(offset + index);
            resized(-1);
            return old;
        }

        public boolean addAll(Collection c) {
            return addAll(size, c);
        }
    }
}
