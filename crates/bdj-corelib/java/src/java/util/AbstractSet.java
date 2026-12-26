package java.util;

public abstract class AbstractSet extends AbstractCollection implements Set {
    protected AbstractSet() {}

    public boolean equals(Object o) {
        if (o == this) {
            return true;
        }
        if (!(o instanceof Set)) {
            return false;
        }
        Collection other = (Collection) o;
        try {
            return other.size() == size() && containsAll(other);
        } catch (ClassCastException e) {
            return false;
        } catch (NullPointerException e) {
            return false;
        }
    }

    public int hashCode() {
        int h = 0;
        for (Iterator it = iterator(); it.hasNext();) {
            Object e = it.next();
            h += e == null ? 0 : e.hashCode();
        }
        return h;
    }

    public boolean removeAll(Collection c) {
        if (size() <= c.size()) {
            return super.removeAll(c);
        }
        boolean changed = false;
        for (Iterator it = c.iterator(); it.hasNext();) {
            changed |= remove(it.next());
        }
        return changed;
    }
}
