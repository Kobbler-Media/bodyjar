package java.util;

/** The part of a tree between two optional bounds: every TreeMap is one, and so are its sub maps. */
final class TreeRange extends AbstractMap implements SortedMap {
    final AvlTree tree;
    private final boolean hasLow;
    private final Object low;
    private final boolean hasHigh;
    private final Object high;

    TreeRange(AvlTree tree) {
        this(tree, false, null, false, null);
    }

    private TreeRange(AvlTree tree, boolean hasLow, Object low, boolean hasHigh, Object high) {
        this.tree = tree;
        this.hasLow = hasLow;
        this.low = low;
        this.hasHigh = hasHigh;
        this.high = high;
    }

    private boolean above(Object key) {
        return !hasLow || tree.compare(key, low) >= 0;
    }

    private boolean below(Object key) {
        return !hasHigh || tree.compare(key, high) < 0;
    }

    AvlTree.Entry first() {
        AvlTree.Entry e = hasLow ? tree.ceiling(low, true) : tree.first;
        return e != null && below(e.key) ? e : null;
    }

    AvlTree.Entry last() {
        AvlTree.Entry e = hasHigh ? tree.floor(high, false) : tree.last;
        return e != null && above(e.key) ? e : null;
    }

    AvlTree.Entry find(Object key) {
        return above(key) && below(key) ? tree.find(key) : null;
    }

    AvlTree.Entry floor(Object key, boolean inclusive) {
        if (!below(key)) {
            return last();
        }
        AvlTree.Entry e = tree.floor(key, inclusive);
        return e != null && above(e.key) ? e : null;
    }

    AvlTree.Entry ceiling(Object key, boolean inclusive) {
        if (!above(key)) {
            return first();
        }
        AvlTree.Entry e = tree.ceiling(key, inclusive);
        return e != null && below(e.key) ? e : null;
    }

    /** Removes {@code e}, which may be null, and returns it. */
    AvlTree.Entry take(AvlTree.Entry e) {
        if (e != null) {
            tree.remove(e);
        }
        return e;
    }

    static Object keyOrFail(AvlTree.Entry e) {
        if (e == null) {
            throw new NoSuchElementException();
        }
        return e.key;
    }

    TreeRange range(boolean fromLow, Object from, boolean toHigh, Object to) {
        tree.compare(fromLow ? from : to, fromLow ? from : to);
        if (fromLow && toHigh && tree.compare(from, to) > 0) {
            throw new IllegalArgumentException("fromKey > toKey");
        }
        if (fromLow && !(above(from) && below(from))) {
            throw new IllegalArgumentException("fromKey out of range");
        }
        if (toHigh && !(above(to) && (below(to) || tree.compare(to, high) == 0))) {
            throw new IllegalArgumentException("toKey out of range");
        }
        return new TreeRange(tree, fromLow || hasLow, fromLow ? from : low, toHigh || hasHigh, toHigh ? to : high);
    }

    public SortedMap subMap(Object fromKey, Object toKey) {
        return range(true, fromKey, true, toKey);
    }

    public SortedMap headMap(Object toKey) {
        return range(false, null, true, toKey);
    }

    public SortedMap tailMap(Object fromKey) {
        return range(true, fromKey, false, null);
    }

    public Comparator comparator() {
        return tree.order;
    }

    public Object firstKey() {
        return keyOrFail(first());
    }

    public Object lastKey() {
        return keyOrFail(last());
    }

    public int size() {
        if (!hasLow && !hasHigh) {
            return tree.size;
        }
        int n = 0;
        for (Iterator it = new Walk(true); it.hasNext(); it.next()) {
            n++;
        }
        return n;
    }

    public boolean isEmpty() {
        return first() == null;
    }

    public boolean containsKey(Object key) {
        return find(key) != null;
    }

    public Object get(Object key) {
        AvlTree.Entry e = find(key);
        return e == null ? null : e.value;
    }

    public Object put(Object key, Object value) {
        if (!above(key) || !below(key)) {
            throw new IllegalArgumentException("key out of range");
        }
        return tree.put(key, value);
    }

    public Object remove(Object key) {
        AvlTree.Entry e = take(find(key));
        return e == null ? null : e.value;
    }

    public Set entrySet() {
        return new Entries();
    }

    private class Entries extends AbstractSet {
        public int size() {
            return TreeRange.this.size();
        }

        public Iterator iterator() {
            return new Walk(true);
        }

        public boolean contains(Object o) {
            return match(o) != null;
        }

        public boolean remove(Object o) {
            return take(match(o)) != null;
        }

        private AvlTree.Entry match(Object o) {
            AvlTree.Entry e = o instanceof Map.Entry ? find(((Map.Entry) o).getKey()) : null;
            return e != null && e.equals(o) ? e : null;
        }

        public void clear() {
            if (hasLow || hasHigh) {
                super.clear();
            } else {
                tree.clear();
            }
        }
    }

    Iterator walk(boolean forward) {
        return new Walk(forward);
    }

    /** Visits the entries in order or backwards. */
    private final class Walk implements Iterator {
        private final boolean forward;
        private AvlTree.Entry next;
        private final AvlTree.Entry end;
        private AvlTree.Entry current;
        private int expected = tree.modCount;

        Walk(boolean forward) {
            this.forward = forward;
            AvlTree.Entry first = first();
            AvlTree.Entry last = first == null ? null : last();
            next = forward ? first : last;
            end = next == null ? null : step(forward ? last : first);
        }

        private AvlTree.Entry step(AvlTree.Entry e) {
            return forward ? e.next : e.prev;
        }

        private void checkUnchanged() {
            if (tree.modCount != expected) {
                throw new ConcurrentModificationException();
            }
        }

        public boolean hasNext() {
            return next != end;
        }

        public Object next() {
            if (next == end) {
                throw new NoSuchElementException();
            }
            checkUnchanged();
            current = next;
            next = step(next);
            return current;
        }

        public void remove() {
            if (current == null) {
                throw new IllegalStateException();
            }
            checkUnchanged();
            tree.remove(current);
            current = null;
            expected = tree.modCount;
        }
    }
}
