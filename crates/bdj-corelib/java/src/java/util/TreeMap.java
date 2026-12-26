package java.util;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

public class TreeMap extends AbstractMap implements SortedMap, Cloneable, Serializable {
    private static final long serialVersionUID = 919286545866124006L;

    private final Comparator comparator;
    private transient TreeRange all;

    public TreeMap() {
        this((Comparator) null);
    }

    public TreeMap(Comparator c) {
        comparator = c;
        all = new TreeRange(new AvlTree(c));
    }

    public TreeMap(Map m) {
        this((Comparator) null);
        putAll(m);
    }

    public TreeMap(SortedMap m) {
        this(m.comparator());
        putAll(m);
    }

    /** What a TreeSet of this map's keys works on. */
    TreeRange range() {
        return all;
    }

    public Comparator comparator() {
        return comparator;
    }

    public int size() {
        return all.tree.size;
    }

    public boolean containsKey(Object key) {
        return all.tree.find(key) != null;
    }

    public Object get(Object key) {
        return all.get(key);
    }

    public Object put(Object key, Object value) {
        return all.tree.put(key, value);
    }

    public Object remove(Object key) {
        return all.remove(key);
    }

    public void clear() {
        all.tree.clear();
    }

    public Set entrySet() {
        return all.entrySet();
    }

    public Object firstKey() {
        return all.firstKey();
    }

    public Object lastKey() {
        return all.lastKey();
    }

    public SortedMap subMap(Object fromKey, Object toKey) {
        return all.subMap(fromKey, toKey);
    }

    public SortedMap headMap(Object toKey) {
        return all.headMap(toKey);
    }

    public SortedMap tailMap(Object fromKey) {
        return all.tailMap(fromKey);
    }

    private static Object key(AvlTree.Entry e) {
        return e == null ? null : e.key;
    }

    private static Map.Entry snapshot(AvlTree.Entry e) {
        return e == null ? null : new KeyValue(e.key, e.value) {
            public Object setValue(Object value) {
                throw new UnsupportedOperationException();
            }
        };
    }

    public Map.Entry firstEntry() {
        return snapshot(all.first());
    }

    public Map.Entry lastEntry() {
        return snapshot(all.last());
    }

    public Map.Entry pollFirstEntry() {
        return snapshot(all.take(all.first()));
    }

    public Map.Entry pollLastEntry() {
        return snapshot(all.take(all.last()));
    }

    public Map.Entry lowerEntry(Object key) {
        return snapshot(all.floor(key, false));
    }

    public Map.Entry floorEntry(Object key) {
        return snapshot(all.floor(key, true));
    }

    public Map.Entry ceilingEntry(Object key) {
        return snapshot(all.ceiling(key, true));
    }

    public Map.Entry higherEntry(Object key) {
        return snapshot(all.ceiling(key, false));
    }

    public Object lowerKey(Object key) {
        return key(all.floor(key, false));
    }

    public Object floorKey(Object key) {
        return key(all.floor(key, true));
    }

    public Object ceilingKey(Object key) {
        return key(all.ceiling(key, true));
    }

    public Object higherKey(Object key) {
        return key(all.ceiling(key, false));
    }

    public Object clone() {
        TreeMap copy = (TreeMap) super.clone();
        copy.all = new TreeRange(new AvlTree(comparator));
        copy.putAll(this);
        return copy;
    }

    private void writeObject(ObjectOutputStream out) throws IOException {
        out.defaultWriteObject();
        MapViews.write(out, this);
    }

    private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
        in.defaultReadObject();
        all = new TreeRange(new AvlTree(comparator));
        MapViews.read(in, this);
    }
}
