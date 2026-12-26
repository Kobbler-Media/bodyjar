package fix;

import java.io.BufferedInputStream;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.StringReader;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.BitSet;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.Map;
import java.util.Properties;
import java.util.Random;
import java.util.Set;
import java.util.SortedMap;
import java.util.SortedSet;
import java.util.Stack;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.Vector;
import java.util.WeakHashMap;

/** Ten thousand random operations on each collection; a digest after every 500 tells where two runs part. */
public class Shuffles {
    private static final int STEPS = 10000;
    private static final Object[] ITEMS = new Object[48];

    static {
        for (int i = 0; i < ITEMS.length; i++) {
            // Few hashes, so that chains form, and an order that is not that of the hashes.
            ITEMS[i] = i % 3 == 0 ? "Aa" + (char) ('a' + i / 6) + (i % 2 == 0 ? "Aa" : "BB") : "k" + i * 37;
        }
    }

    /** One operation on a collection chosen by the random numbers it draws. */
    private abstract static class Subject {
        final Random r;
        final boolean nulls;

        Subject(int seed, boolean nulls) {
            r = new Random(seed);
            this.nulls = nulls;
        }

        abstract Object step();

        abstract Object state();

        Object item() {
            int i = r.nextInt(ITEMS.length + 1);
            return i < ITEMS.length ? ITEMS[i] : nulls ? null : ITEMS[0];
        }

        List items() {
            List out = new ArrayList();
            for (int n = r.nextInt(6); n > 0; n--) {
                out.add(item());
            }
            return out;
        }
    }

    private static String run(Subject s) {
        StringBuffer out = new StringBuffer();
        int h = 0;
        for (int i = 1; i <= STEPS; i++) {
            String did;
            try {
                did = String.valueOf(s.step());
            } catch (RuntimeException e) {
                did = e.getClass().getName();
            }
            h = h * 31 + did.hashCode();
            if (i % 20 == 0) {
                h = h * 31 + String.valueOf(s.state()).hashCode();
            }
            if (i % 500 == 0) {
                out.append(Integer.toHexString(h)).append(' ');
            }
        }
        return out.toString();
    }

    private static class Pair extends Nulls.Pair {
        Pair(Object key, Object value) {
            super(key, value);
        }
    }

    /** Removes, replaces and reads at random on the way through a map. */
    private static String walk(Iterator it, Random r, boolean entries) {
        StringBuffer out = new StringBuffer();
        while (it.hasNext()) {
            Object o = it.next();
            // An entry means nothing once it is removed.
            out.append(o).append(o == null ? 0 : o.hashCode()).append(',');
            int what = r.nextInt(12);
            if (what == 0) {
                it.remove();
                out.append('-');
            } else if (entries && what == 1) {
                Map.Entry e = (Map.Entry) o;
                out.append(e.setValue("set" + r.nextInt(5))).append(e);
            }
        }
        return out.toString();
    }

    private static class Maps extends Subject {
        final Map m;
        /** Whether the order of iteration is the same from run to run. */
        final boolean ordered;

        Maps(Map m, int seed, boolean nulls, boolean ordered) {
            super(seed, nulls);
            this.m = m;
            this.ordered = ordered;
        }

        /** Comparing a linked map reads it in the order of the other, which is a hash map's own affair. */
        Map copy() {
            return m instanceof LinkedHashMap ? new LinkedHashMap(m) : new HashMap(m);
        }

        Map few() {
            Map out = new LinkedHashMap();
            for (int n = r.nextInt(5); n > 0; n--) {
                out.put(item(), item());
            }
            return out;
        }

        Object step() {
            switch (r.nextInt(ordered ? 26 : 20)) {
                case 0: case 1: case 2: case 3: case 4: return m.put(item(), item());
                case 5: return m.remove(item());
                case 6: return m.get(item());
                case 7: return "" + m.containsKey(item()) + m.containsValue(item());
                case 8: return "" + m.keySet().remove(item());
                case 9: return "" + m.keySet().contains(item()) + m.values().contains(item());
                case 10: return "" + m.entrySet().remove(new Pair(item(), item()));
                case 11: {
                    Object k = item();
                    return "" + m.entrySet().contains(new Pair(k, m.get(k))) + m.entrySet().contains(new Pair(k, item()));
                }
                case 12: m.putAll(few()); return "" + m.size();
                case 13: return "" + m.keySet().removeAll(items());
                case 14: return "" + m.values().removeAll(Collections.singleton(item()));
                case 15: return "" + m.keySet().containsAll(items()) + m.isEmpty() + m.keySet().size() + m.values().size();
                case 16: return "" + (m instanceof IdentityHashMap ? 0 : m.hashCode()) + m.equals(copy()) + copy().equals(m) + new LinkedHashMap(m).equals(m);
                case 17: {
                    Map other = copy();
                    other.put(item(), item());
                    return "" + m.equals(other) + other.equals(m) + m.keySet().equals(other.keySet());
                }
                case 18: {
                    if (r.nextInt(40) == 0) {
                        m.clear();
                    }
                    return "" + m.size();
                }
                case 19: {
                    Object k = item();
                    Object v = m.get(k);
                    return "" + m.entrySet().remove(new Pair(k, v)) + m.containsKey(k);
                }
                case 20: return "" + m.values().remove(item());
                case 21: return walk(m.entrySet().iterator(), r, true);
                case 22: return walk(m.keySet().iterator(), r, false);
                case 23: return walk(m.values().iterator(), r, false);
                case 24: {
                    List keep = new ArrayList(m.keySet());
                    keep.remove(item());
                    return "" + m.keySet().retainAll(keep) + Arrays.asList(m.keySet().toArray(new Object[3]));
                }
                default: {
                    Iterator it = m.keySet().iterator();
                    m.put(item(), "late");
                    return it.next();
                }
            }
        }

        Object state() {
            if (ordered) {
                return m + "" + m.values() + m.keySet() + m.entrySet();
            }
            List all = new ArrayList();
            for (Iterator it = m.entrySet().iterator(); it.hasNext();) {
                all.add(it.next().toString());
            }
            Collections.sort(all);
            return all;
        }
    }

    static String hashMap() {
        return run(new Maps(new HashMap(), 1, true, true));
    }

    static String hashtable() {
        return run(new Maps(new Hashtable(), 2, true, true));
    }

    static String linkedHashMap() {
        return run(new Maps(new LinkedHashMap(), 3, true, true)) + run(new Maps(new LinkedHashMap(16, 0.75f, true), 4, true, true));
    }

    static String weakHashMap() {
        return run(new Maps(new WeakHashMap(), 5, true, false));
    }

    static String identityHashMap() {
        return run(new Maps(new IdentityHashMap(), 6, true, false));
    }

    private static class SortedMaps extends Maps {
        SortedMaps(SortedMap m, int seed) {
            super(m, seed, false, true);
        }

        private SortedMap part(SortedMap of) {
            Object a = item();
            Object b = item();
            int kind = r.nextInt(3);
            return kind == 0 ? of.headMap(a) : kind == 1 ? of.tailMap(a) : of.subMap(a, b);
        }

        Object step() {
            SortedMap sorted = (SortedMap) m;
            switch (r.nextInt(8)) {
                case 0: return "" + sorted.firstKey() + sorted.lastKey();
                case 1: return part(sorted).toString();
                case 2: return "" + part(sorted).put(item(), item());
                case 3: return "" + part(sorted).remove(item()) + part(sorted).size();
                case 4: return "" + part(sorted).firstKey() + part(sorted).lastKey();
                case 5: return "" + part(part(sorted)).entrySet() + part(sorted).containsKey(item()) + part(sorted).get(item());
                case 6: return r.nextInt(6) > 0 ? "" : walk(part(sorted).entrySet().iterator(), r, true);
                default: return super.step();
            }
        }
    }

    static String treeMap() {
        return run(new SortedMaps(new TreeMap(), 7)) + run(new SortedMaps(new TreeMap(Collections.reverseOrder()), 8));
    }

    private static class Collected extends Subject {
        final Collection c;

        Collected(Collection c, int seed, boolean nulls) {
            super(seed, nulls);
            this.c = c;
        }

        Object step() {
            switch (r.nextInt(14)) {
                case 0: case 1: case 2: case 3: return "" + c.add(item());
                case 4: return "" + c.remove(item());
                case 5: return "" + c.contains(item()) + c.containsAll(items());
                case 6: return "" + c.addAll(items());
                case 7: return "" + c.removeAll(items());
                case 8: {
                    List keep = new ArrayList(c);
                    keep.removeAll(items());
                    return "" + c.retainAll(keep);
                }
                case 9: return walk(c.iterator(), r, false);
                case 10: return "" + c.hashCode() + c.size() + c.isEmpty();
                case 11: return Arrays.asList(c.toArray(new Object[r.nextInt(40)]));
                case 12: {
                    if (r.nextInt(40) == 0) {
                        c.clear();
                    }
                    return "" + c.size();
                }
                default: {
                    Iterator it = c.iterator();
                    c.add(item());
                    return it.next();
                }
            }
        }

        Object state() {
            return c + "" + c.size();
        }
    }

    private static class Sets extends Collected {
        Sets(Set s, int seed, boolean nulls) {
            super(s, seed, nulls);
        }

        Object step() {
            if (r.nextInt(6) > 0) {
                return super.step();
            }
            Set other = new HashSet(c);
            other.add(item());
            return "" + c.equals(other) + other.equals(c) + c.equals(new LinkedHashSet(c)) + new HashSet(c).equals(c);
        }
    }

    static String hashSet() {
        return run(new Sets(new HashSet(), 11, true));
    }

    static String linkedHashSet() {
        return run(new Sets(new LinkedHashSet(), 12, true));
    }

    static String treeSet() {
        return run(new Sets(new TreeSet(), 13, false) {
            private SortedSet part(SortedSet of) {
                int kind = r.nextInt(3);
                return kind == 0 ? of.headSet(item()) : kind == 1 ? of.tailSet(item()) : of.subSet(item(), item());
            }

            Object step() {
                SortedSet s = (SortedSet) c;
                switch (r.nextInt(6)) {
                    case 0: return "" + s.first() + s.last();
                    case 1: return "" + part(s) + part(s).size();
                    case 2: return "" + part(s).add(item()) + part(s).remove(item());
                    case 3: return "" + part(part(s)).contains(item()) + part(s).first() + part(s).last();
                    default: return super.step();
                }
            }
        });
    }

    private static class Lists extends Collected {
        Lists(List l, int seed) {
            super(l, seed, true);
        }

        private String wander(ListIterator it) {
            StringBuffer out = new StringBuffer();
            for (int n = r.nextInt(12); n > 0; n--) {
                try {
                    switch (r.nextInt(7)) {
                        case 0: case 1: out.append(it.next()); break;
                        case 2: out.append(it.previous()); break;
                        case 3: it.add(item()); break;
                        case 4: it.set(item()); break;
                        case 5: it.remove(); break;
                        default: out.append(it.hasNext()).append(it.hasPrevious()).append(it.nextIndex()).append(it.previousIndex());
                    }
                } catch (RuntimeException e) {
                    out.append(e.getClass().getName());
                }
            }
            return out.toString();
        }

        /** An index, now and then a wrong one. */
        int index(int size) {
            return r.nextInt(size + 2) - (r.nextInt(20) == 0 ? 1 : 0);
        }

        Object step() {
            final List l = (List) c;
            // The list would grow without end.
            while (l.size() > 60) {
                l.remove(l.size() - 1);
            }
            int size = l.size();
            switch (r.nextInt(24)) {
                case 0: l.add(index(size), item()); return "" + l.size();
                case 1: return l.remove(index(size));
                case 2: return l.set(index(size), item());
                case 3: return l.get(index(size));
                case 4: return "" + l.indexOf(item()) + l.lastIndexOf(item());
                case 5: return "" + l.addAll(index(size), items());
                case 6: return wander(l.listIterator(index(size)));
                case 7: {
                    int from = index(size);
                    List part = l.subList(from, from + r.nextInt(8));
                    String was = part.toString() + part.hashCode() + part.indexOf(item());
                    switch (r.nextInt(6)) {
                        case 0: part.clear(); break;
                        case 1: part.add(item()); break;
                        case 2: was += part.remove(item()); break;
                        case 3: was += wander(part.listIterator()); break;
                        case 4: was += part.addAll(items()); break;
                        default: was += part.equals(new LinkedList(part));
                    }
                    return was + part;
                }
                case 8: return "" + l.equals(new ArrayList(l)) + new LinkedList(l).equals(l) + l.equals(new HashSet(l));
                case 9: {
                    if (!l.contains(null) && r.nextInt(5) == 0) {
                        Collections.sort(l);
                    }
                    return l.toString();
                }
                case 10: Collections.reverse(l); return "" + l.size();
                case 11: Collections.shuffle(l, new Random(r.nextInt())); return "" + l.size();
                case 12: {
                    List part = l.subList(0, size / 2);
                    l.add(item());
                    return part.toString();
                }
                default: return super.step();
            }
        }
    }

    static String arrayList() {
        return run(new Lists(new ArrayList(), 21));
    }

    static String linkedList() {
        return run(new Lists(new LinkedList(), 22) {
            Object step() {
                LinkedList l = (LinkedList) c;
                switch (r.nextInt(20)) {
                    case 0: l.addFirst(item()); return "" + l.getLast();
                    case 1: l.addLast(item()); return "" + l.getFirst();
                    case 2: return "" + l.removeFirst() + l.removeLast();
                    case 3: return "" + l.getFirst() + l.getLast();
                    case 4: return l.clone();
                    default: return super.step();
                }
            }
        });
    }

    static String vector() {
        return run(new Lists(new Stack(), 23) {
            Object step() {
                Stack s = (Stack) c;
                switch (r.nextInt(30)) {
                    case 0: return s.push(item());
                    case 1: return s.pop();
                    case 2: return "" + s.peek() + s.empty() + s.search(item());
                    case 3: s.insertElementAt(item(), index(s.size())); return "" + s.size();
                    case 4: s.removeElementAt(index(s.size())); return "" + s.size();
                    case 5: s.setElementAt(item(), index(s.size())); return "" + s.size();
                    case 6: return "" + s.removeElement(item()) + s.indexOf(item(), index(s.size()));
                    case 7: return "" + s.lastIndexOf(item(), index(s.size()));
                    case 8: return "" + s.firstElement() + s.lastElement() + s.elementAt(index(s.size()));
                    case 9: s.setSize(r.nextInt(50)); return "" + s.size();
                    case 10: return Collections.list(s.elements());
                    default: return super.step();
                }
            }
        }) + run(new Lists(new Vector(3, 5), 24));
    }

    static String wrapped() {
        return run(new Lists(Collections.synchronizedList(new ArrayList()), 25))
                + run(new Maps(Collections.synchronizedMap(new LinkedHashMap()), 26, true, true));
    }

    /** Reads, skips, marks and resets in a buffer smaller than what is marked. */
    static String bufferedInput() {
        final byte[] data = new byte[60000];
        new Random(5).nextBytes(data);
        return run(new Subject(32, false) {
            private BufferedInputStream in = open();

            private BufferedInputStream open() {
                return new BufferedInputStream(new ByteArrayInputStream(data), 1 + r.nextInt(40));
            }

            Object step() {
                try {
                    switch (r.nextInt(12)) {
                        case 0: in.mark(r.nextInt(100)); return "mark";
                        case 1: case 2: in.reset(); return "reset";
                        case 3: return "" + in.skip(r.nextInt(50) - 2);
                        case 4: in = r.nextInt(8) == 0 ? open() : in; return "" + in.available();
                        case 5: case 6: case 7: return "" + in.read();
                        default:
                            byte[] b = new byte[r.nextInt(60)];
                            int off = r.nextInt(10) - 1;
                            return in.read(b, off, r.nextInt(60) - 1) + Arrays.toString(b);
                    }
                } catch (IOException e) {
                    return e.getMessage();
                }
            }

            Object state() {
                return null;
            }
        });
    }

    static String properties() {
        final String[] parts = {"a", "key", "=", ":", " ", "\t", "\f", "\n", "\r", "\r\n", "\\", "\\", "#", "!", "\\u0041",
            "\\u00", "\\n", "4", "\u00e9", "\\\nb", "\\\r\n c"};
        return run(new Subject(33, false) {
            Object step() {
                StringBuffer text = new StringBuffer();
                for (int n = r.nextInt(16); n > 0; n--) {
                    text.append(parts[r.nextInt(parts.length)]);
                }
                Properties p = new Properties();
                try {
                    p.load(new StringReader(text.append(".").toString()));
                } catch (IOException e) {
                    return e;
                }
                return new TreeMap(p);
            }

            Object state() {
                return null;
            }
        });
    }

    static String bitSet() {
        final BitSet bits = new BitSet();
        return run(new Subject(31, false) {
            private BitSet other() {
                BitSet b = new BitSet();
                for (int n = r.nextInt(60); n > 0; n--) {
                    b.set(r.nextInt(200));
                }
                return b;
            }

            Object step() {
                int a = r.nextInt(200) - (r.nextInt(50) == 0 ? 200 : 0);
                int b = a + r.nextInt(80) - (r.nextInt(50) == 0 ? 80 : 0);
                switch (r.nextInt(16)) {
                    case 0: case 1: bits.set(a); return "" + bits.length();
                    case 2: bits.clear(a); return "" + bits.cardinality();
                    case 3: bits.flip(a, b); return "" + bits.cardinality();
                    case 4: bits.set(a, b); return "" + bits.cardinality();
                    case 5: bits.clear(a, b); return "" + bits.cardinality();
                    case 6: return "" + bits.get(a) + bits.get(a, b);
                    case 7: return "" + bits.nextSetBit(a) + bits.nextClearBit(a);
                    case 8: bits.and(other()); return "" + bits.length();
                    case 9: bits.or(other()); return "" + bits.length();
                    case 10: bits.xor(other()); return "" + bits.length();
                    case 11: bits.andNot(other()); return "" + bits.length();
                    case 12: return "" + bits.intersects(other()) + bits.isEmpty();
                    case 13: return "" + bits.hashCode() + bits.equals(bits.clone());
                    case 14: bits.flip(a); return "" + bits.length();
                    default: bits.set(a, r.nextBoolean()); return "" + bits.length();
                }
            }

            Object state() {
                return bits;
            }
        });
    }
}
