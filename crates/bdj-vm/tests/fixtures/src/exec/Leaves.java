package exec;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.Hashtable;
import java.util.Vector;

/** Calls every method with a leaf, on receivers and arguments picked by index. */
public class Leaves {
    static class PlainVector extends Vector {}
    static class PlainList extends ArrayList {}
    static class PlainMap extends HashMap {}
    static class PlainTable extends Hashtable {}

    static class LoudVector extends Vector {
        int calls;
        public int size() { calls++; return super.size() + 100; }
        public Object get(int i) { calls++; return "get" + i; }
        public Object elementAt(int i) { calls++; return super.elementAt(i / 2); }
        public boolean add(Object o) { calls++; return false; }
        public void addElement(Object o) { calls++; super.addElement("loud"); super.addElement(o); }
    }
    static class LoudList extends ArrayList {
        int calls;
        public int size() { calls++; return -1; }
        public Object get(int i) { calls++; return super.get(0); }
        public boolean add(Object o) { calls++; return super.add(o) && super.add(o); }
    }
    static class LoudMap extends HashMap {
        int calls;
        public int size() { calls++; return super.size() * 2; }
        public Object get(Object k) { calls++; return super.get("Aa"); }
        public Object put(Object k, Object v) { calls++; return super.put("Aa", v); }
    }
    static class LoudTable extends Hashtable {
        int calls;
        public int size() { calls++; return super.size() * 2; }
        public Object get(Object k) { calls++; return super.get("Aa"); }
        public Object put(Object k, Object v) { calls++; return super.put("Aa", v); }
    }
    /** Collides with "Aa", "BB" and 2112, and equals only one of them. */
    static class Key {
        int asked;
        public int hashCode() { return 2112; }
        public boolean equals(Object o) { asked++; return "BB".equals(o); }
    }

    static String[] strings;
    static Object[] keys;
    static StringBuilder[] builders;
    static StringBuffer[] buffers;
    static Vector[] vectors;
    static ArrayList[] lists;
    static HashMap[] maps;
    static Hashtable[] tables;
    static Object[] all;

    static void setUp() {
        strings = new String[] {
            "", "Aa", "BB", "AaAa", "BBBB", "AaBB", "\u0000", "\ud83d\ude00", new String("Aa"), "a longer string", null};
        keys = new Object[strings.length + 12];
        for (int i = 0; i < strings.length; i++) keys[i] = strings[i];
        int[] numbers = {0, -1, 1, 16, 17, 33, 2112, 2112, Integer.MIN_VALUE, Integer.MAX_VALUE, 65536};
        for (int i = 0; i < numbers.length; i++) keys[strings.length + i] = new Integer(numbers[i]);
        keys[keys.length - 1] = new Key();
        builders = new StringBuilder[] {new StringBuilder(), new StringBuilder(1), new StringBuilder("seed"), null};
        buffers = new StringBuffer[] {new StringBuffer(), new StringBuffer(1), new StringBuffer("seed"), null};
        vectors = new Vector[] {new Vector(), new Vector(1), new Vector(3, 2), new PlainVector(), new LoudVector(), null};
        lists = new ArrayList[] {new ArrayList(), new PlainList(), new LoudList(), null};
        maps = new HashMap[] {new HashMap(), new HashMap(), new PlainMap(), new LoudMap(), null};
        tables = new Hashtable[] {new Hashtable(), new Hashtable(), new PlainTable(), new LoudTable(), null};
        all = new Object[] {strings, keys, builders, buffers, vectors, lists, maps, tables};
    }

    static Object box(int v) { return new Integer(v); }
    static Object box(boolean v) { return new Integer(v ? 1 : 0); }

    static Object call(int op, int r, int a, int b) {
        String s = strings[r % strings.length];
        Object key = keys[a % keys.length];
        Object value = keys[(b & 0xffff) % keys.length];
        StringBuilder sb = builders[r % builders.length];
        StringBuffer sf = buffers[r % buffers.length];
        Vector v = vectors[r % vectors.length];
        ArrayList l = lists[r % lists.length];
        HashMap m = maps[r % maps.length];
        Hashtable t = tables[r % tables.length];
        switch (op) {
            case 0: return box(s.length());
            case 1: return box(s.isEmpty());
            case 2: return box(s.charAt(b));
            case 3: return box(s.equals(key));
            case 4: return box(s.hashCode());
            case 5: return box(((Integer) keys[strings.length + a % 11]).intValue());
            case 6: return box(((Integer) keys[strings.length + a % 11]).hashCode());
            case 7: return box(sb.length());
            case 8: return sb.append((char) b);
            case 9: return sb.append(b);
            case 10: return sb.append(strings[a % strings.length]);
            case 11: return box(sf.length());
            case 12: return sf.append((char) b);
            case 13: return sf.append(b);
            case 14: return sf.append(strings[a % strings.length]);
            case 15: return box(v.size());
            case 16: return v.get(b);
            case 17: return v.elementAt(b);
            case 18: return box(v.add(key));
            case 19: v.addElement(key); return null;
            case 20: return box(l.size());
            case 21: return l.get(b);
            case 22: return box(l.add(key));
            case 23: return box(m.size());
            case 24: return m.get(key);
            case 25: return m.put(key, value);
            case 26: return box(t.size());
            case 27: return t.get(key);
            case 28: return t.put(key, value);
            case 29: return box(Math.abs(b));
            case 30: return box(Math.max(b, r - 30));
            case 31: return box(Math.min(b, r - 30));
            case 32: return new Integer(b);
            // The rest have no leaf; they keep the state moving.
            case 33: return box(v.removeElement(key));
            case 34: v.clear(); return null;
            case 35: v.trimToSize(); return null;
            case 36: l.clear(); return null;
            case 37: return m.remove(key);
            case 38: return t.remove(key);
            case 39: m.clear(); return null;
            case 40: t.clear(); return null;
            case 41: builders[r % builders.length] = new StringBuilder(b & 7); return null;
            case 42: buffers[r % buffers.length] = new StringBuffer(b & 7); return null;
            default: throw new IllegalArgumentException();
        }
    }

    /** The result, or what was thrown in an array of one. */
    static Object attempt(int op, int r, int a, int b) {
        try {
            return call(op, r, a, b);
        } catch (Throwable t) {
            return new Throwable[] {t};
        }
    }

    static Object everything() { return all; }

    static final Vector sharedVector = new Vector();
    static final Hashtable sharedTable = new Hashtable();
    static final StringBuffer sharedText = new StringBuffer();
    static int wrong;

    static class Racer extends Thread {
        final int rounds;
        Racer(int rounds) { this.rounds = rounds; }

        public void run() {
            int bad = 0;
            for (int i = 0; i < rounds; i++) {
                synchronized (sharedVector) {
                    int size = sharedVector.size();
                    sharedVector.addElement(box(size));
                    if (sharedVector.size() != size + 1) bad++;
                    if (((Integer) sharedVector.elementAt(size)).intValue() != size) bad++;
                }
                synchronized (sharedTable) {
                    int n = ((Integer) sharedTable.get("n")).intValue();
                    if (((Integer) sharedTable.put("n", box(n + 1))).intValue() != n) bad++;
                }
                synchronized (sharedText) {
                    int length = sharedText.length();
                    sharedText.append('a').append(7).append("bc");
                    if (sharedText.length() != length + 4) bad++;
                }
                // Outside the monitor: any value, but always a consistent one.
                int size = sharedVector.size();
                if (((Integer) sharedVector.elementAt(size - 1)).intValue() != size - 1) bad++;
            }
            synchronized (sharedVector) {
                wrong += bad;
            }
        }
    }

    static String race(int threads, int rounds) throws InterruptedException {
        sharedTable.put("n", box(0));
        Racer[] racers = new Racer[threads];
        for (int i = 0; i < threads; i++) (racers[i] = new Racer(rounds)).start();
        for (int i = 0; i < threads; i++) racers[i].join();
        return wrong + " " + sharedVector.size() + " " + sharedTable.get("n") + " " + sharedText.length();
    }
}
