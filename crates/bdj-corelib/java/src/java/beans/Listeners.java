package java.beans;

import java.util.EventListener;
import java.util.Hashtable;
import java.util.Vector;

/** Listeners of one bean: some for every property, some for a named one. */
final class Listeners {
    private final Vector common = new Vector();
    private final Hashtable named = new Hashtable();

    /** Ignores a null name or listener, as the support classes specify. */
    synchronized void add(String name, EventListener listener) {
        if (name == null || listener == null) {
            return;
        }
        Vector of = (Vector) named.get(name);
        if (of == null) {
            of = new Vector();
            named.put(name, of);
        }
        of.addElement(listener);
    }

    synchronized void add(EventListener listener) {
        if (listener != null) {
            common.addElement(listener);
        }
    }

    synchronized void remove(String name, EventListener listener) {
        Vector of = name == null ? null : (Vector) named.get(name);
        if (of != null && of.removeElement(listener) && of.isEmpty()) {
            named.remove(name);
        }
    }

    synchronized void remove(EventListener listener) {
        common.removeElement(listener);
    }

    synchronized boolean has(String name) {
        return !common.isEmpty() || name != null && named.containsKey(name);
    }

    synchronized String[] names() {
        return (String[]) named.keySet().toArray(new String[named.size()]);
    }

    synchronized Object[] common() {
        return common.toArray();
    }

    synchronized Object[] named(String name) {
        Vector of = name == null ? null : (Vector) named.get(name);
        return of == null ? new Object[0] : of.toArray();
    }

    /** Whom a change of {@code name} concerns, in calling order. */
    synchronized Object[] concerned(String name) {
        Object[] first = common();
        Object[] then = named(name);
        Object[] all = new Object[first.length + then.length];
        System.arraycopy(first, 0, all, 0, first.length);
        System.arraycopy(then, 0, all, first.length, then.length);
        return all;
    }
}
