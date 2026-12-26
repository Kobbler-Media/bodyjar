package java.util;

/** A height-balanced search tree. Its entries are also linked in key order, so walking it compares nothing. */
final class AvlTree {
    static final class Entry extends KeyValue {
        Entry left;
        Entry right;
        Entry parent;
        Entry prev;
        Entry next;
        private int height = 1;

        Entry(Object key, Object value) {
            super(key, value);
        }
    }

    final Comparator order;
    Entry first;
    Entry last;
    int size;
    int modCount;
    private Entry root;

    AvlTree(Comparator order) {
        this.order = order;
    }

    int compare(Object a, Object b) {
        return order == null ? ((Comparable) a).compareTo(b) : order.compare(a, b);
    }

    Entry find(Object key) {
        if (key == null && order == null) {
            throw new NullPointerException();
        }
        Entry e = root;
        while (e != null) {
            int c = compare(key, e.key);
            if (c == 0) {
                return e;
            }
            e = c < 0 ? e.left : e.right;
        }
        return null;
    }

    /** The last entry below {@code key}, or at it when {@code inclusive}. */
    Entry floor(Object key, boolean inclusive) {
        Entry best = null;
        Entry e = root;
        while (e != null) {
            int c = compare(key, e.key);
            if (c == 0 && inclusive) {
                return e;
            }
            if (c > 0) {
                best = e;
            }
            e = c > 0 ? e.right : e.left;
        }
        return best;
    }

    /** The first entry above {@code key}, or at it when {@code inclusive}. */
    Entry ceiling(Object key, boolean inclusive) {
        Entry best = null;
        Entry e = root;
        while (e != null) {
            int c = compare(key, e.key);
            if (c == 0 && inclusive) {
                return e;
            }
            if (c < 0) {
                best = e;
            }
            e = c < 0 ? e.left : e.right;
        }
        return best;
    }

    Object put(Object key, Object value) {
        if (root == null) {
            compare(key, key);
            root = first = last = new Entry(key, value);
            size = 1;
            modCount++;
            return null;
        }
        Entry parent = root;
        while (true) {
            int c = compare(key, parent.key);
            if (c == 0) {
                return parent.setValue(value);
            }
            Entry child = c < 0 ? parent.left : parent.right;
            if (child == null) {
                attach(new Entry(key, value), parent, c < 0);
                return null;
            }
            parent = child;
        }
    }

    private void attach(Entry e, Entry parent, boolean before) {
        e.parent = parent;
        if (before) {
            parent.left = e;
            link(parent.prev, e);
            link(e, parent);
        } else {
            parent.right = e;
            link(e, parent.next);
            link(parent, e);
        }
        size++;
        modCount++;
        rebalance(parent);
    }

    private void link(Entry a, Entry b) {
        if (a == null) {
            first = b;
        } else {
            a.next = b;
        }
        if (b == null) {
            last = a;
        } else {
            b.prev = a;
        }
    }

    void remove(Entry e) {
        Entry changed;
        if (e.left != null && e.right != null) {
            Entry heir = e.next;
            if (heir.parent == e) {
                changed = heir;
            } else {
                changed = heir.parent;
                replace(heir, heir.right);
                heir.right = e.right;
                heir.right.parent = heir;
            }
            heir.left = e.left;
            heir.left.parent = heir;
            heir.height = e.height;
            replace(e, heir);
        } else {
            changed = e.parent;
            replace(e, e.left == null ? e.right : e.left);
        }
        link(e.prev, e.next);
        size--;
        modCount++;
        rebalance(changed);
    }

    void clear() {
        root = first = last = null;
        size = 0;
        modCount++;
    }

    private static int height(Entry e) {
        return e == null ? 0 : e.height;
    }

    private static void measure(Entry e) {
        e.height = Math.max(height(e.left), height(e.right)) + 1;
    }

    /** Puts {@code next} where {@code old} hangs. */
    private void replace(Entry old, Entry next) {
        Entry parent = old.parent;
        if (parent == null) {
            root = next;
        } else if (parent.left == old) {
            parent.left = next;
        } else {
            parent.right = next;
        }
        if (next != null) {
            next.parent = parent;
        }
    }

    /** Rotates {@code e} above its parent. */
    private Entry lift(Entry e) {
        Entry parent = e.parent;
        Entry inner;
        if (parent.left == e) {
            inner = e.right;
            parent.left = inner;
            e.right = parent;
        } else {
            inner = e.left;
            parent.right = inner;
            e.left = parent;
        }
        if (inner != null) {
            inner.parent = parent;
        }
        replace(parent, e);
        parent.parent = e;
        measure(parent);
        measure(e);
        return e;
    }

    private void rebalance(Entry e) {
        while (e != null) {
            int before = e.height;
            int lean = height(e.left) - height(e.right);
            if (lean > 1) {
                Entry child = e.left;
                e = lift(height(child.left) < height(child.right) ? lift(child.right) : child);
            } else if (lean < -1) {
                Entry child = e.right;
                e = lift(height(child.right) < height(child.left) ? lift(child.left) : child);
            } else {
                measure(e);
            }
            if (e.height == before) {
                return;
            }
            e = e.parent;
        }
    }
}
