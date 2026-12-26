package java.util;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

public class TreeSet extends AbstractSet implements SortedSet, Cloneable, Serializable {
    private static final long serialVersionUID = -2479143000061671589L;

    private transient TreeRange keys;

    public TreeSet() {
        this((Comparator) null);
    }

    public TreeSet(Comparator c) {
        this(new TreeRange(new AvlTree(c)));
    }

    public TreeSet(Collection c) {
        this((Comparator) null);
        addAll(c);
    }

    public TreeSet(SortedSet s) {
        this(s.comparator());
        addAll(s);
    }

    private TreeSet(TreeRange keys) {
        this.keys = keys;
    }

    public Comparator comparator() {
        return keys.comparator();
    }

    public int size() {
        return keys.size();
    }

    public boolean isEmpty() {
        return keys.isEmpty();
    }

    public boolean contains(Object o) {
        return keys.containsKey(o);
    }

    public boolean add(Object o) {
        return keys.put(o, Boolean.TRUE) == null;
    }

    public boolean remove(Object o) {
        return keys.remove(o) != null;
    }

    public void clear() {
        keys.clear();
    }

    public Iterator iterator() {
        return new MapViews.Part(keys.walk(true), true);
    }

    public Iterator descendingIterator() {
        return new MapViews.Part(keys.walk(false), true);
    }

    public Object first() {
        return keys.firstKey();
    }

    public Object last() {
        return keys.lastKey();
    }

    public SortedSet subSet(Object fromElement, Object toElement) {
        return new TreeSet(keys.range(true, fromElement, true, toElement));
    }

    public SortedSet headSet(Object toElement) {
        return new TreeSet(keys.range(false, null, true, toElement));
    }

    public SortedSet tailSet(Object fromElement) {
        return new TreeSet(keys.range(true, fromElement, false, null));
    }

    private static Object key(AvlTree.Entry e) {
        return e == null ? null : e.key;
    }

    public Object lower(Object e) {
        return key(keys.floor(e, false));
    }

    public Object floor(Object e) {
        return key(keys.floor(e, true));
    }

    public Object ceiling(Object e) {
        return key(keys.ceiling(e, true));
    }

    public Object higher(Object e) {
        return key(keys.ceiling(e, false));
    }

    public Object pollFirst() {
        return key(keys.take(keys.first()));
    }

    public Object pollLast() {
        return key(keys.take(keys.last()));
    }

    public Object clone() {
        TreeSet copy = (TreeSet) super.clone();
        copy.keys = new TreeRange(new AvlTree(comparator()));
        copy.addAll(this);
        return copy;
    }

    private void writeObject(ObjectOutputStream out) throws IOException {
        out.defaultWriteObject();
        out.writeObject(comparator());
        out.writeInt(size());
        for (Iterator it = iterator(); it.hasNext();) {
            out.writeObject(it.next());
        }
    }

    private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
        in.defaultReadObject();
        keys = new TreeRange(new AvlTree((Comparator) in.readObject()));
        for (int n = in.readInt(); n > 0; n--) {
            add(in.readObject());
        }
    }
}
