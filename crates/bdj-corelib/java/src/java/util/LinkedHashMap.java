package java.util;

/**
 * The inherited table maps each key to its {@link Node}. HashMap's natives never call an overridden
 * member, so everything that reads or writes values is overridden here.
 */
public class LinkedHashMap extends HashMap implements Map {
    private static final long serialVersionUID = 3801124242820219131L;

    private final boolean accessOrder;
    private transient Node eldest;
    private transient Node newest;

    static final class Node extends KeyValue {
        Node before;
        Node after;

        Node(Object key, Object value) {
            super(key, value);
        }
    }

    public LinkedHashMap() {
        accessOrder = false;
    }

    public LinkedHashMap(int initialCapacity) {
        this(initialCapacity, 0.75f);
    }

    public LinkedHashMap(int initialCapacity, float loadFactor) {
        this(initialCapacity, loadFactor, false);
    }

    public LinkedHashMap(int initialCapacity, float loadFactor, boolean accessOrder) {
        super(initialCapacity, loadFactor);
        this.accessOrder = accessOrder;
    }

    public LinkedHashMap(Map m) {
        this();
        putAll(m);
    }

    protected boolean removeEldestEntry(Map.Entry eldest) {
        return false;
    }

    private void append(Node n) {
        n.before = newest;
        n.after = null;
        if (newest == null) {
            eldest = n;
        } else {
            newest.after = n;
        }
        newest = n;
    }

    private void unlink(Node n) {
        if (n.before == null) {
            eldest = n.after;
        } else {
            n.before.after = n.after;
        }
        if (n.after == null) {
            newest = n.before;
        } else {
            n.after.before = n.before;
        }
    }

    private Node touch(Object key) {
        Node n = (Node) super.get(key);
        if (accessOrder && n != null && n != newest) {
            modCount++;
            unlink(n);
            append(n);
        }
        return n;
    }

    public Object get(Object key) {
        Node n = touch(key);
        return n == null ? null : n.value;
    }

    public Object put(Object key, Object value) {
        Node n = touch(key);
        if (n != null) {
            return n.setValue(value);
        }
        n = new Node(key, value);
        super.put(key, n);
        append(n);
        if (removeEldestEntry(eldest)) {
            remove(eldest.key);
        }
        return null;
    }

    public void putAll(Map m) {
        MapViews.putAll(this, m);
    }

    public Object remove(Object key) {
        Node n = (Node) super.remove(key);
        if (n == null) {
            return null;
        }
        unlink(n);
        return n.value;
    }

    public void clear() {
        super.clear();
        eldest = newest = null;
    }

    public boolean containsValue(Object value) {
        for (Node n = eldest; n != null; n = n.after) {
            if (KeyValue.same(value, n.value)) {
                return true;
            }
        }
        return false;
    }

    public Set keySet() {
        return new MapViews.Keys(this);
    }

    public Collection values() {
        return new MapViews.Values(this);
    }

    public Set entrySet() {
        return new Entries();
    }

    public int hashCode() {
        return entrySet().hashCode();
    }

    public Object clone() {
        LinkedHashMap copy = (LinkedHashMap) HashMapExt.emptyCopy(this);
        copy.eldest = copy.newest = null;
        copy.putAll(this);
        return copy;
    }

    private class Entries extends AbstractSet {
        public int size() {
            return LinkedHashMap.this.size();
        }

        public Iterator iterator() {
            return new Walk();
        }

        public boolean contains(Object o) {
            if (!(o instanceof Map.Entry)) {
                return false;
            }
            Node n = (Node) LinkedHashMap.super.get(((Map.Entry) o).getKey());
            return n != null && n.equals(o);
        }

        public boolean remove(Object o) {
            if (!contains(o)) {
                return false;
            }
            LinkedHashMap.this.remove(((Map.Entry) o).getKey());
            return true;
        }

        public void clear() {
            LinkedHashMap.this.clear();
        }
    }

    private class Walk implements Iterator {
        private Node next = eldest;
        private Node current;
        private int expected = modCount;

        private void checkUnchanged() {
            if (modCount != expected) {
                throw new ConcurrentModificationException();
            }
        }

        public boolean hasNext() {
            return next != null;
        }

        public Object next() {
            checkUnchanged();
            if (next == null) {
                throw new NoSuchElementException();
            }
            current = next;
            next = next.after;
            return current;
        }

        public void remove() {
            if (current == null) {
                throw new IllegalStateException();
            }
            checkUnchanged();
            LinkedHashMap.this.remove(current.key);
            current = null;
            expected = modCount;
        }
    }
}
