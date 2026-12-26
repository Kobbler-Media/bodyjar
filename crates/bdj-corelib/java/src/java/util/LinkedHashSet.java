package java.util;

import java.io.Serializable;

/** Overrides what HashSet's natives would do straight on the table, past the LinkedHashMap. */
public class LinkedHashSet extends HashSet implements Set, Cloneable, Serializable {
    private static final long serialVersionUID = -2851667679971038690L;

    public LinkedHashSet() {
        map = new LinkedHashMap();
    }

    public LinkedHashSet(int initialCapacity) {
        map = new LinkedHashMap(initialCapacity);
    }

    public LinkedHashSet(int initialCapacity, float loadFactor) {
        map = new LinkedHashMap(initialCapacity, loadFactor);
    }

    public LinkedHashSet(Collection c) {
        this();
        addAll(c);
    }

    public boolean add(Object o) {
        return map.put(o, Boolean.TRUE) == null;
    }

    public boolean addAll(Collection c) {
        boolean changed = false;
        for (Iterator it = c.iterator(); it.hasNext();) {
            changed |= add(it.next());
        }
        return changed;
    }

    public boolean remove(Object o) {
        return map.remove(o) != null;
    }

    public void clear() {
        map.clear();
    }

    public Iterator iterator() {
        return map.keySet().iterator();
    }

    public Object[] toArray() {
        return toArray(new Object[size()]);
    }
}
