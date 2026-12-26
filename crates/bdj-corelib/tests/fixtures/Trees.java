package fix;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.BitSet;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.EmptyStackException;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Observable;
import java.util.Observer;
import java.util.Random;
import java.util.SortedMap;
import java.util.SortedSet;
import java.util.Stack;
import java.util.TreeMap;
import java.util.TreeSet;

public class Trees {
    private static final String[] WORDS = {"pear", "fig", "apple", "kiwi", "date", "lime", "plum", "mango"};

    private static Map fill(Map m) {
        for (int i = 0; i < WORDS.length; i++) {
            m.put(WORDS[i], new Integer(i));
        }
        return m;
    }

    static String stack() {
        final Stack s = new Stack();
        String empty = Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return s.pop();
            }
        }) + s.empty();
        s.push("a");
        s.push("b");
        s.push("a");
        return Fix.of(empty, s.peek(), s.search("a"), s.search("b"), s.search("x"), s.pop(), s, s.empty(),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Stack().peek();
            }
        }), new EmptyStackException().getMessage());
    }

    static String orderedMap() {
        TreeMap m = (TreeMap) fill(new TreeMap());
        final TreeMap f = m;
        Object old = m.put("fig", "new");
        return Fix.of(m, old, m.size(), m.firstKey(), m.lastKey(), m.comparator(), m.get("none"), m.remove("kiwi"),
                m.remove("kiwi"), m.keySet(), m.values(), m.containsKey("lime"), m.containsValue("new"),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return f.get(null);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return f.put(new Integer(1), "");
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new TreeMap().firstKey();
            }
        }), m.equals(new HashMap(m)), m.hashCode() == new HashMap(m).hashCode());
    }

    static String ranges() {
        final TreeMap m = (TreeMap) fill(new TreeMap());
        final SortedMap mid = m.subMap("date", "mango");
        String before = String.valueOf(mid) + " " + mid.size() + mid.firstKey() + mid.lastKey();
        mid.put("grape", "g");
        mid.remove("fig");
        m.put("elder", "e");
        String after = String.valueOf(mid) + " " + m;
        SortedMap nested = mid.tailMap("grape").headMap("lime");
        String inner = String.valueOf(nested);
        nested.clear();
        return Fix.of(before, after, inner, m, m.headMap("date"), m.tailMap("mango"), mid.get("pear"),
                mid.containsKey("apple"), mid.remove("apple"),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return mid.put("zebra", "");
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return m.subMap("z", "a");
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return mid.headMap("zebra");
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return m.subMap("x", "y").firstKey();
            }
        }));
    }

    static String iteration() {
        final TreeMap m = (TreeMap) fill(new TreeMap());
        StringBuffer out = new StringBuffer();
        for (Iterator it = m.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            if (e.getKey().toString().length() == 4) {
                it.remove();
            } else {
                out.append(e).append(e.setValue("v")).append(' ');
            }
        }
        final Iterator stale = m.keySet().iterator();
        m.put("new", "n");
        return Fix.of(out, m, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return stale.next();
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new TreeSet().iterator().next();
            }
        }),
                m.entrySet().contains(new TreeMap(Collections.singletonMap("new", "n")).entrySet().iterator().next()));
    }

    static String orderedSet() {
        TreeSet s = new TreeSet(Arrays.asList(WORDS));
        boolean again = s.add("fig");
        SortedSet tail = s.tailSet("kiwi");
        tail.remove("lime");
        TreeSet reversed = new TreeSet(Collections.reverseOrder());
        reversed.addAll(s);
        TreeSet copy = (TreeSet) s.clone();
        copy.clear();
        return Fix.of(again, s, s.first(), s.last(), tail, s.headSet("date"), s.subSet("b", "g"), reversed,
                new TreeSet((SortedSet) reversed).first(), s.size(), copy, s.contains("lime"),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new TreeSet().first();
            }
        }), new TreeSet((Collection) reversed).first());
    }

    static String comparators() {
        Comparator byLength = new Comparator() {
            public int compare(Object a, Object b) {
                return ((String) a).length() - ((String) b).length();
            }
        };
        TreeMap m = (TreeMap) fill(new TreeMap(byLength));
        TreeMap copy = new TreeMap((SortedMap) m);
        copy.put("strawberry", "s");
        return Fix.of(m, m.get("any"), copy, copy.comparator() == byLength, new TreeMap((Map) m).comparator() == byLength);
    }

    /** Enough random edits to exercise every rebalancing. */
    static String churn() {
        Random r = new Random(42);
        TreeMap m = new TreeMap();
        long sum = 0;
        for (int i = 0; i < 1500; i++) {
            Integer key = new Integer(r.nextInt(300));
            Object was = r.nextInt(3) == 0 ? m.remove(key) : m.put(key, new Integer(i));
            sum = sum * 31 + (was == null ? 0 : ((Integer) was).intValue());
        }
        int last = -1;
        boolean ordered = true;
        int n = 0;
        for (Iterator it = m.keySet().iterator(); it.hasNext(); n++) {
            int k = ((Integer) it.next()).intValue();
            ordered &= k > last;
            last = k;
        }
        return Fix.of(sum, ordered, n, m.size(), m.hashCode(), m.subMap(new Integer(50), new Integer(120)).size());
    }

    static String insertionOrder() {
        LinkedHashMap m = (LinkedHashMap) fill(new LinkedHashMap());
        m.put("fig", "again");
        m.remove("kiwi");
        m.put("kiwi", "back");
        LinkedHashMap copy = (LinkedHashMap) m.clone();
        m.keySet().remove("pear");
        m.values().remove("again");
        Iterator it = m.entrySet().iterator();
        it.next();
        it.remove();
        return Fix.of(copy, m, m.size(), copy.size(), m.containsValue("back"), m.get("kiwi"), copy.equals(new HashMap(copy)),
                new LinkedHashMap(copy).keySet(), copy.hashCode() == new HashMap(copy).hashCode(), m.isEmpty(),
                m.containsKey("pear"));
    }

    static String accessOrder() {
        LinkedHashMap cache = new LinkedHashMap(16, 0.75f, true) {
            protected boolean removeEldestEntry(Map.Entry eldest) {
                return size() > 4;
            }
        };
        fill(cache);
        String full = cache.toString();
        cache.get("lime");
        cache.get("nothing");
        cache.put("date", "d");
        String used = cache.toString();
        cache.put("extra", "x");
        return Fix.of(full, used, cache);
    }

    static String linkedSet() {
        LinkedHashSet s = new LinkedHashSet(Arrays.asList(WORDS));
        s.remove("apple");
        boolean again = s.add("pear");
        s.add("apple");
        LinkedHashSet copy = (LinkedHashSet) s.clone();
        s.retainAll(Arrays.asList(new Object[] {"apple", "pear", "lime"}));
        return Fix.of(again, copy, s, s.contains("fig"), Arrays.asList(s.toArray()), s.size(), copy.size(),
                s.equals(new TreeSet(s)));
    }

    static String identity() {
        String a = new String("k");
        String b = new String("k");
        IdentityHashMap m = new IdentityHashMap();
        m.put(a, "a");
        m.put(b, "b");
        m.put(null, "n");
        String got = "" + m.get(a) + m.get(b) + m.get(new String("k")) + m.get(null) + m.size();
        for (int i = 0; i < 100; i++) {
            m.put(new Integer(1000 + i), "i");
        }
        int grown = m.size();
        for (Iterator it = m.keySet().iterator(); it.hasNext();) {
            if (it.next() instanceof Integer) {
                it.remove();
            }
        }
        m.remove(a);
        return Fix.of(got, grown, m.size(), m.containsKey(a), m.containsKey(b), m.containsValue("b"),
                m.containsValue(new String("b")), m.keySet().contains(b), m.values().size());
    }

    private static class Subject extends Observable {
        void change(Object arg) {
            setChanged();
            notifyObservers(arg);
        }
    }

    static String observers() {
        final StringBuffer seen = new StringBuffer();
        Subject s = new Subject();
        Observer first = new Observer() {
            public void update(Observable o, Object arg) {
                seen.append("1").append(arg);
            }
        };
        Observer second = new Observer() {
            public void update(Observable o, Object arg) {
                seen.append("2").append(arg).append(o.hasChanged());
            }
        };
        s.addObserver(first);
        s.addObserver(first);
        s.addObserver(second);
        s.notifyObservers("quiet");
        s.change("x");
        s.deleteObserver(first);
        s.change(null);
        int n = s.countObservers();
        s.deleteObservers();
        return Fix.of(seen, n, s.countObservers());
    }

    static String algorithms() {
        List l = new ArrayList(Arrays.asList(WORDS));
        Collections.rotate(l, 3);
        String rotated = String.valueOf(l);
        Collections.rotate(l, -11);
        Collections.shuffle(l, new Random(7));
        String shuffled = String.valueOf(l);
        Collections.sort(l, Collections.reverseOrder());
        List nums = Arrays.asList(new Object[] {"a", "b", "a", "b", "a"});
        List ab = Arrays.asList(new Object[] {"a", "b"});
        return Fix.of(rotated, shuffled, l, Collections.indexOfSubList(nums, ab), Collections.lastIndexOfSubList(nums, ab),
                Collections.lastIndexOfSubList(ab, nums), Collections.frequency(nums, "a"),
                Collections.disjoint(ab, l), Collections.replaceAll(nums, "b", null), nums);
    }

    static String sortedViews() {
        final SortedMap fixed = Collections.unmodifiableSortedMap((SortedMap) fill(new TreeMap()));
        final SortedSet set = Collections.unmodifiableSortedSet(new TreeSet(Arrays.asList(WORDS)));
        SortedMap locked = Collections.synchronizedSortedMap(new TreeMap(fixed));
        locked.headMap("fig").clear();
        Map plain = Collections.synchronizedMap(new TreeMap(fixed));
        plain.keySet().remove("fig");
        return Fix.of(fixed.headMap("fig"), fixed.lastKey(), set.tailSet("mango"), set.first(), locked, plain,
                Collections.synchronizedSortedSet(new TreeSet(set)).subSet("a", "f"),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return fixed.put("", "");
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return fixed.tailMap("fig").remove("fig");
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Boolean(set.headSet("z").add("x"));
            }
        }));
    }

    static String bitRanges() {
        BitSet b = new BitSet();
        b.set(3, 70);
        b.clear(10, 60);
        b.flip(5);
        b.flip(0, 4);
        final BitSet f = b;
        BitSet other = new BitSet();
        other.set(65);
        int length = b.length();
        BitSet part = b.get(60, 100);
        boolean meets = b.intersects(other);
        String all = b.toString();
        b.set(60, 200, false);
        String cut = b.toString() + b.length();
        b.clear();
        return Fix.of(all, length, part, meets, cut, b.isEmpty(), b.length(), b.intersects(other),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return f.get(5, 2);
            }
        }));
    }

    static String arrayValues() {
        final Object[] nested = {"a", new int[] {1, 2}, new Object[] {"b", null}, null, new double[][] {{0.5}}};
        Object[] same = {"a", new int[] {1, 2}, new Object[] {"b", null}, null, new double[][] {{0.5}}};
        String[] names = (String[]) Arrays.copyOf(new String[] {"x", "y"}, 3);
        Object[] loop = {"self", null};
        loop[1] = loop;
        return Fix.of(Arrays.deepEquals(nested, same), Arrays.deepToString(nested),
                Arrays.deepHashCode(nested) == Arrays.deepHashCode(same), Arrays.hashCode(new Object[] {"a", null}),
                Arrays.hashCode(new long[] {1L << 40, -1}), Arrays.hashCode(new double[] {1.5, -0.0}),
                Arrays.hashCode(new boolean[] {true, false}), Arrays.hashCode((int[]) null), Arrays.deepToString(loop),
                names.length, Arrays.copyOfRange(names, 1, 5).getClass(),
                Arrays.copyOf(new Object[] {"o"}, 1, String[].class).getClass(),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Arrays.copyOfRange(nested, 6, 7);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Arrays.copyOf(nested, -1);
            }
        }));
    }

    static String searches() {
        final int[] ints = {1, 3, 5, 7};
        return Fix.of(Arrays.binarySearch(ints, 5), Arrays.binarySearch(ints, 4), Arrays.binarySearch(ints, 0, 2, 5),
                Arrays.binarySearch(new byte[] {-3, 2}, (byte) 2), Arrays.binarySearch(new char[] {'a', 'c'}, 'b'),
                Arrays.binarySearch(new double[] {-1, -0.0, 0.0, Double.NaN}, 0.0),
                Arrays.binarySearch(new float[] {1, Float.NaN}, Float.NaN), Arrays.binarySearch(new long[0], 1L),
                Arrays.binarySearch(new String[] {"a", "c"}, "c"),
                Arrays.binarySearch(new String[] {"c", "b", "a"}, "a", Collections.reverseOrder()),
                Arrays.binarySearch(new String[] {"a", "c", "d"}, 1, 3, "b"),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(Arrays.binarySearch(ints, 1, 9, 5));
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(Arrays.binarySearch(ints, 3, 2, 5));
            }
        }));
    }
}
