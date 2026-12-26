package java.util;

public abstract class AbstractSequentialList extends AbstractList {
    protected AbstractSequentialList() {}

    public abstract ListIterator listIterator(int index);

    private ListIterator at(int index) {
        ListIterator it = listIterator(index);
        if (!it.hasNext()) {
            throw new IndexOutOfBoundsException("Index: " + index);
        }
        return it;
    }

    public Object get(int index) {
        return at(index).next();
    }

    public Object set(int index, Object element) {
        ListIterator it = at(index);
        Object old = it.next();
        it.set(element);
        return old;
    }

    public void add(int index, Object element) {
        listIterator(index).add(element);
    }

    public Object remove(int index) {
        ListIterator it = at(index);
        Object old = it.next();
        it.remove();
        return old;
    }

    public Iterator iterator() {
        return listIterator();
    }
}
