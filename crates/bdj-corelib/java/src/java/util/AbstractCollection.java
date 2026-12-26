package java.util;

public abstract class AbstractCollection implements Collection {
    protected AbstractCollection() {}

    public abstract Iterator iterator();

    public abstract int size();

    public boolean isEmpty() {
        return size() == 0;
    }

    public boolean contains(Object o) {
        for (Iterator it = iterator(); it.hasNext();) {
            Object e = it.next();
            if (o == null ? e == null : o.equals(e)) {
                return true;
            }
        }
        return false;
    }

    public Object[] toArray() {
        Object[] out = new Object[size()];
        int n = 0;
        for (Iterator it = iterator(); it.hasNext() && n < out.length;) {
            out[n++] = it.next();
        }
        return out;
    }

    public Object[] toArray(Object[] a) {
        int size = size();
        Object[] out = a.length >= size ? a : Arrays.copyOf(a, size);
        Iterator it = iterator();
        for (int i = 0; i < size; i++) {
            out[i] = it.next();
        }
        if (out.length > size) {
            out[size] = null;
        }
        return out;
    }

    public boolean add(Object o) {
        throw new UnsupportedOperationException();
    }

    public boolean remove(Object o) {
        for (Iterator it = iterator(); it.hasNext();) {
            Object e = it.next();
            if (o == null ? e == null : o.equals(e)) {
                it.remove();
                return true;
            }
        }
        return false;
    }

    public boolean containsAll(Collection c) {
        for (Iterator it = c.iterator(); it.hasNext();) {
            if (!contains(it.next())) {
                return false;
            }
        }
        return true;
    }

    public boolean addAll(Collection c) {
        boolean changed = false;
        for (Iterator it = c.iterator(); it.hasNext();) {
            changed |= add(it.next());
        }
        return changed;
    }

    public boolean removeAll(Collection c) {
        return filter(c, true);
    }

    public boolean retainAll(Collection c) {
        return filter(c, false);
    }

    private boolean filter(Collection c, boolean removeMatches) {
        if (c == null) {
            throw new NullPointerException();
        }
        boolean changed = false;
        for (Iterator it = iterator(); it.hasNext();) {
            if (c.contains(it.next()) == removeMatches) {
                it.remove();
                changed = true;
            }
        }
        return changed;
    }

    public void clear() {
        for (Iterator it = iterator(); it.hasNext();) {
            it.next();
            it.remove();
        }
    }

    public String toString() {
        StringBuffer out = new StringBuffer("[");
        for (Iterator it = iterator(); it.hasNext();) {
            Object e = it.next();
            out.append(e == this ? "(this Collection)" : String.valueOf(e));
            if (it.hasNext()) {
                out.append(", ");
            }
        }
        return out.append(']').toString();
    }
}
