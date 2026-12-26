package exec;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Enumeration;
import java.util.EventObject;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.NoSuchElementException;
import java.util.Vector;

// java.util collections, called through interfaces. The methods print nothing.
public class Colls {

    public static int alSurface() {
        List<Object> l = new ArrayList<Object>();
        l.add("a");
        l.add("b");
        l.add("c");
        int r = 0;
        if (l.size() == 3) r |= 1;
        if ("b".equals(l.get(1))) r |= 2;
        Object old = l.set(1, "B");
        if ("b".equals(old) && "B".equals(l.get(1))) r |= 4;
        if (l.contains("a") && !l.contains("z")) r |= 8;
        if (l.indexOf("c") == 2 && l.indexOf("z") == -1) r |= 16;
        if (l.lastIndexOf("B") == 1) r |= 32;
        if (l.remove("a")) r |= 64;
        if (!l.remove("zz")) r |= 128;
        if (l.size() == 2) r |= 256;
        Object[] ta = l.toArray();
        if (ta.length == 2 && "B".equals(ta[0])) r |= 512;
        l.add(0, "z");
        if ("z".equals(l.get(0))) r |= 1024;
        Object rem0 = l.remove(0);
        if ("z".equals(rem0)) r |= 2048;
        List<Object> g = new ArrayList<Object>();
        for (int i = 0; i < 12; i++) g.add(Integer.valueOf(i));
        Object[] snap = g.toArray();
        g.add("x");
        if (snap.length == 12) r |= 4096;
        l.clear();
        if (l.isEmpty() && l.size() == 0) r |= 8192;
        return r;
    }

    public static int llSurface() {
        LinkedList<Object> q = new LinkedList<Object>();
        q.addLast("b");
        q.add("c");
        q.addFirst("a");
        q.push("p");
        int r = 0;
        if (q.size() == 4) r |= 1;
        if ("p".equals(q.getFirst()) && "c".equals(q.getLast())) r |= 2;
        if ("p".equals(q.element()) && "p".equals(q.peekFirst())) r |= 4;
        if ("c".equals(q.pollLast()) && q.size() == 3) r |= 8;
        if ("p".equals(q.pop()) && "a".equals(q.peek())) r |= 16;
        if ("b".equals(q.poll()) && q.isEmpty()) r |= 32;
        q.add(null);
        q.add("x");
        q.remove(null);
        if (q.size() == 1 && "x".equals(q.element())) r |= 64;
        if (q.contains("x") && q.indexOf("x") == 0) r |= 128;
        q.addLast("y");
        q.add(1, "mid");
        if (q.size() == 3 && "x".equals(q.get(0)) && "mid".equals(q.get(1))
                && "y".equals(q.get(2))) r |= 256;
        q.set(1, "MID");
        if ("MID".equals(q.get(1))) r |= 512;
        LinkedList<Object> c2 = (LinkedList<Object>) q.clone();
        q.addLast("z");
        if (c2.size() == 3 && q.size() == 4) r |= 1024;
        q.clear();
        if (q.isEmpty()) r |= 2048;
        return r;
    }

    public static int vecSurface() {
        Vector<Object> v = new Vector<Object>();
        v.addElement("a");
        v.add("b");
        v.insertElementAt("mid", 1);
        int r = 0;
        if (v.size() == 3) r |= 1;
        if (v.capacity() == 10) r |= 2;
        // The capacity field is protected, so only growth shows the increment.
        Vector<Object> gi = new Vector<Object>(2, 3);
        for (int i = 0; i < 3; i++) gi.addElement("x");
        if (gi.capacity() == 5) r |= 1;
        if ("a".equals(v.get(0)) && "mid".equals(v.elementAt(1))) r |= 4;
        Object old = v.set(0, "A");
        if ("a".equals(old) && "A".equals(v.get(0))) r |= 8;
        if (v.removeElement("b") && !v.removeElement("zz")) r |= 16;
        if (v.size() == 2) r |= 32;
        v.setSize(4);
        v.addElement("d");
        if (v.size() == 4 && "d".equals(v.get(3))) r |= 64;
        v.setSize(2);
        v.trimToSize();
        if (v.capacity() == 2) r |= 128;
        Enumeration<Object> e = v.elements();
        v.addElement("late");
        if (e.hasMoreElements()) {
            String first = (String) e.nextElement();
            if ("A".equals(first)) r |= 256;
        }
        Vector<Object> c2 = (Vector<Object>) v.clone();
        v.addElement("z");
        if (c2.size() == 3 && v.size() == 4) r |= 512;
        v.clear();
        if (v.isEmpty()) r |= 1024;
        return r;
    }

    public static int itrWalk() {
        List<Object> l = new ArrayList<Object>();
        l.add("a");
        l.add("b");
        l.add("c");
        int r = 0;
        Iterator<Object> it = l.iterator();
        int n = 0;
        while (it.hasNext()) {
            String s = (String) it.next();
            if ("b".equals(s)) n |= 1;
        }
        if (n == 1 && !it.hasNext()) r |= 2;
        Iterator<Object> it2 = l.iterator();
        it2.next();
        it2.next();
        it2.remove();
        if (l.size() == 2 && "a".equals(l.get(0)) && "c".equals(l.get(1))) r |= 4;
        if ("c".equals(it2.next())) r |= 8;
        ListIterator<Object> li = l.listIterator();
        li.next();
        li.set("A");
        if ("A".equals(l.get(0))) r |= 16;
        if (li.nextIndex() == 1 && li.previousIndex() == 0) r |= 32;
        li.add("mid");
        if (l.size() == 3 && "mid".equals(l.get(1))) r |= 64;
        if ("mid".equals(li.previous()) && li.hasPrevious()) r |= 128;
        li.remove();
        if (l.size() == 2 && "A".equals(l.get(0))) r |= 256;
        ListIterator<Object> li2 = l.listIterator(1);
        if (li2.hasNext() && "c".equals(li2.next())) r |= 512;
        LinkedList<Object> q = new LinkedList<Object>();
        q.add("x");
        q.add("y");
        Iterator<Object> qi = q.iterator();
        qi.next();
        qi.remove();
        if (q.size() == 1 && "y".equals(q.element())) r |= 1024;
        return r;
    }

    public static int cmeBits() {
        int r = 0;
        if (cmeOnAdd(new ArrayList<Object>())) r |= 1;
        if (cmeOnAdd(new LinkedList<Object>())) r |= 2;
        if (cmeOnAdd(new Vector<Object>())) r |= 4;
        if (!cmeOnSet(new ArrayList<Object>())) r |= 8;
        if (!cmeOnSet(new LinkedList<Object>())) r |= 16;
        if (!cmeOnSet(new Vector<Object>())) r |= 32;
        if (removeThenNext(new ArrayList<Object>())) r |= 64;
        if (removeThenNext(new LinkedList<Object>())) r |= 128;
        if (removeThenNext(new Vector<Object>())) r |= 256;
        return r;
    }

    static boolean cmeOnAdd(List<Object> l) {
        l.add("a");
        l.add("b");
        Iterator<Object> it = l.iterator();
        it.next();
        l.add("c");
        try {
            it.next();
            return false;
        } catch (java.util.ConcurrentModificationException e) {
            return true;
        }
    }

    static boolean cmeOnSet(List<Object> l) {
        l.add("a");
        l.add("b");
        Iterator<Object> it = l.iterator();
        it.next();
        l.set(0, "A");
        try {
            it.next();
            return false;
        } catch (java.util.ConcurrentModificationException e) {
            return true;
        }
    }

    static boolean removeThenNext(List<Object> l) {
        l.add("a");
        l.add("b");
        Iterator<Object> it = l.iterator();
        it.next();
        it.remove();
        try {
            return "b".equals(it.next());
        } catch (RuntimeException e) {
            return false;
        }
    }

    static class Kv implements Comparable<Kv> {
        final int key;
        final String tag;

        Kv(int key, String tag) {
            this.key = key;
            this.tag = tag;
        }

        public int compareTo(Kv o) {
            return Integer.compare(key, o.key);
        }

        public String toString() {
            return tag;
        }
    }

    static class Rev implements Comparator<Object> {
        public int compare(Object a, Object b) {
            return ((Kv) b).key - ((Kv) a).key;
        }
    }

    public static int arraysSortBits() {
        int r = 0;
        int[] mi = { 5, Integer.MIN_VALUE, 0, Integer.MAX_VALUE, -3 };
        Arrays.sort(mi);
        if (mi[0] == Integer.MIN_VALUE && mi[1] == -3 && mi[4] == Integer.MAX_VALUE) r |= 1;
        double[] z = { 0.0, -0.0, 1.0, -1.0 };
        Arrays.sort(z);
        if (Double.doubleToRawLongBits(z[0]) == Double.doubleToRawLongBits(-1.0)
                && Double.doubleToRawLongBits(z[1]) == Double.doubleToRawLongBits(-0.0)
                && z[2] == 0.0 && z[3] == 1.0) r |= 2;
        double[] nan = { Double.NaN, 1.0, Double.NEGATIVE_INFINITY };
        Arrays.sort(nan);
        if (Double.isNaN(nan[2])) r |= 4;
        // Bits 8, 16 and 32 are never set: String.equals on a Kv is false. sortStabilityBits checks
        // stability.
        Object[] kvs = { new Kv(1, "a"), new Kv(0, "b"), new Kv(1, "c"),
                         new Kv(0, "d"), new Kv(1, "e"), new Kv(0, "f") };
        Arrays.sort(kvs);
        if ("b".equals(kvs[0]) && "d".equals(kvs[1]) && "f".equals(kvs[2])
                && "a".equals(kvs[3]) && "c".equals(kvs[4]) && "e".equals(kvs[5])) r |= 8;
        Object[] kvs2 = { new Kv(1, "a"), new Kv(1, "c"), new Kv(0, "b") };
        Arrays.sort(kvs2, new Rev());
        if ("a".equals(kvs2[0]) && "c".equals(kvs2[1]) && "b".equals(kvs2[2])) r |= 16;
        Object[] kvs3 = { new Kv(2, "x"), new Kv(1, "y") };
        Arrays.sort(kvs3, null);
        if ("y".equals(kvs3[0]) && "x".equals(kvs3[1])) r |= 32;
        return r;
    }

    public static int sortStabilityBits() {
        int r = 0;
        Object[] kvs = { new Kv(1, "a"), new Kv(0, "b"), new Kv(1, "c"),
                         new Kv(0, "d"), new Kv(1, "e"), new Kv(0, "f") };
        Arrays.sort(kvs);
        // The stub Object declares no toString, so read the tags through Kv.toString().
        if ("b".equals(((Kv) kvs[0]).toString()) && "d".equals(((Kv) kvs[1]).toString())
                && "f".equals(((Kv) kvs[2]).toString()) && "a".equals(((Kv) kvs[3]).toString())
                && "c".equals(((Kv) kvs[4]).toString()) && "e".equals(((Kv) kvs[5]).toString())) r |= 1;
        Object[] kvs2Arr = { new Kv(1, "a"), new Kv(1, "c"), new Kv(0, "b") };
        List<Kv> kvs2 = new ArrayList<Kv>();
        for (Object o : kvs2Arr) {
            kvs2.add((Kv) o);
        }
        Collections.sort(kvs2);
        if ("b".equals(kvs2.get(0).toString()) && "a".equals(kvs2.get(1).toString())
                && "c".equals(kvs2.get(2).toString())) r |= 2;
        return r;
    }

    public static int binarySearchBits() {
        int r = 0;
        int[] bs = { 1, 3, 5, 7, 9 };
        if (Arrays.binarySearch(bs, 5) == 2) r |= 1;
        if (Arrays.binarySearch(bs, 0) == -1) r |= 2;
        if (Arrays.binarySearch(bs, 6) == -4) r |= 4;
        if (Arrays.binarySearch(bs, 10) == -6) r |= 8;
        if (Arrays.binarySearch(new int[0], 1) == -1) r |= 16;
        int[] dup = { 2, 2, 2, 2 };
        if (Arrays.binarySearch(dup, 2) == 1) r |= 32;
        if (Arrays.binarySearch(dup, 3) == -5) r |= 64;
        Object[] obs = { "a", "c", "e" };
        if (Arrays.binarySearch(obs, "c") == 1) r |= 128;
        if (Arrays.binarySearch(obs, "b") == -2) r |= 256;
        if (Arrays.binarySearch(obs, "b", new RevStr()) == -4) r |= 512;
        return r;
    }

    static class RevStr implements Comparator<Object> {
        public int compare(Object a, Object b) {
            return ((String) b).compareTo((String) a);
        }
    }

    public static int arraysCopyFillBits() {
        int r = 0;
        int[] co = { 1, 2, 3 };
        int[] shorter = Arrays.copyOf(co, 2);
        if (shorter.length == 2 && shorter[1] == 2) r |= 1;
        int[] longer = Arrays.copyOf(co, 5);
        if (longer.length == 5 && longer[3] == 0 && longer[4] == 0) r |= 2;
        int[] pad = Arrays.copyOfRange(co, 1, 5);
        if (pad.length == 4 && pad[0] == 2 && pad[2] == 0 && pad[3] == 0) r |= 4;
        int[] empty = Arrays.copyOfRange(co, 3, 3);
        if (empty.length == 0) r |= 8;
        Object[] oco = { "a", "b" };
        Object[] bigger = Arrays.copyOf(oco, 3);
        if (bigger.length == 3 && "b".equals(bigger[1]) && bigger[2] == null) r |= 16;
        int[] fi = new int[4];
        Arrays.fill(fi, 7);
        Arrays.fill(fi, 1, 3, 9);
        if (fi[0] == 7 && fi[1] == 9 && fi[2] == 9 && fi[3] == 7) r |= 32;
        Object[] fo = new Object[3];
        Arrays.fill(fo, "x");
        Arrays.fill(fo, 0, 1, null);
        if (fo[0] == null && "x".equals(fo[1]) && "x".equals(fo[2])) r |= 64;
        if (Arrays.toString(new int[] { 1, 2, 3 }).equals("[1, 2, 3]")) r |= 128;
        if (Arrays.toString(new int[0]).equals("[]")) r |= 256;
        if (Arrays.toString(new Object[] { "a", null, 3 }).equals("[a, null, 3]")) r |= 512;
        if (Arrays.toString(new boolean[] { true, false }).equals("[true, false]")) r |= 1024;
        if (Arrays.toString(new char[] { 'a', 'z' }).equals("[a, z]")) r |= 2048;
        double[] d2 = { 1.5 };
        if (Arrays.toString(d2).equals("[1.5]")) r |= 4096;
        return r;
    }

    public static int nestedShape() {
        String s = Arrays.toString(new Object[] { new int[] { 1, 2 } });
        if (!s.startsWith("[[I@") || !s.endsWith("]")) return 0;
        int at = s.indexOf('@');
        if (at < 0 || at + 1 >= s.length() - 1) return 0;
        String hash = s.substring(at + 1, s.length() - 1);
        if (hash.length() == 0) return 0;
        for (int i = 0; i < hash.length(); i++) {
            char c = hash.charAt(i);
            if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'))) return 0;
        }
        return 1;
    }

    public static int typeChecks() {
        Object al = new ArrayList<Object>();
        Object ll = new LinkedList<Object>();
        Object v = new Vector<Object>();
        int r = 0;
        if (al instanceof List && al instanceof java.util.Collection) r |= 1;
        if (ll instanceof List && ll instanceof java.util.Collection) r |= 2;
        if (v instanceof List && v instanceof java.util.Collection) r |= 4;
        if (al instanceof java.lang.Cloneable && al instanceof java.io.Serializable) r |= 8;
        if (v instanceof java.util.RandomAccess) r |= 16;
        if (!(al instanceof Iterator) && !(ll instanceof Enumeration)) r |= 32;
        List<Object> up = new ArrayList<Object>();
        up.add("a");
        List<Object> up2 = new LinkedList<Object>();
        up2.add("b");
        if (up.size() == 1 && up2.size() == 1 && "a".equals(up.get(0))) r |= 64;
        EventObject ev = new EventObject("src");
        if ("src".equals(ev.getSource())) r |= 128;
        if (ev instanceof java.io.Serializable && ev instanceof EventObject) r |= 256;
        MyEvent me = new MyEvent(42);
        if ("ignored".equals(me.getSource()) && me.tag() == 42) r |= 512;
        if (me.toString().equals("exec.Colls$MyEvent")) r |= 1024;
        try {
            throw new NoSuchElementException("m");
        } catch (RuntimeException e) {
            if ("m".equals(e.getMessage())) r |= 2048;
        }
        try {
            throw new java.util.ConcurrentModificationException("c");
        } catch (RuntimeException e) {
            if ("c".equals(e.getMessage())) r |= 4096;
        }
        try {
            throw new ArrayIndexOutOfBoundsException();
        } catch (java.lang.IndexOutOfBoundsException e) {
            r |= 8192;
        }
        return r;
    }

    static class MyEvent extends EventObject {
        private final int tag;

        MyEvent(int tag) {
            super("ignored");
            this.tag = tag;
        }

        int tag() {
            return tag;
        }

        public String toString() {
            return "exec.Colls$MyEvent";
        }
    }

    public static int faultGetOob() {
        List<Object> l = new ArrayList<Object>();
        l.add("a");
        throw (RuntimeException) l.get(5);
    }

    public static int faultLlEmptyFirst() {
        LinkedList<Object> q = new LinkedList<Object>();
        throw (RuntimeException) q.getFirst();
    }

    public static int faultCme() {
        List<Object> l = new ArrayList<Object>();
        l.add("a");
        Iterator<Object> it = l.iterator();
        l.add("b");
        throw (RuntimeException) it.next();
    }

    public static int faultIseDoubleRemove() {
        List<Object> l = new ArrayList<Object>();
        l.add("a");
        Iterator<Object> it = l.iterator();
        it.next();
        it.remove();
        it.remove();
        return 0;
    }

    public static int faultCastToIterator() {
        Object al = new ArrayList<Object>();
        return ((Iterator<Object>) al).hasNext() ? 1 : 0;
    }

    public static int faultNegCapacity() {
        return new ArrayList<Object>(-1).size();
    }

    public static int faultItrExhausted() {
        List<Object> l = new ArrayList<Object>();
        Iterator<Object> it = l.iterator();
        throw (RuntimeException) it.next();
    }
}