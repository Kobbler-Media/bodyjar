package fix;

import java.util.AbstractCollection;
import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.Vector;

public class Lists {
    private static List[] each() {
        return new List[] {new ArrayList(), new LinkedList(), new Vector()};
    }

    private static List abc(List l) {
        l.add("a");
        l.add("b");
        l.add("c");
        return l;
    }

    /** The disc's call sites name the abstract classes and pass concrete lists. */
    private static Object throughAbstract(AbstractCollection c, AbstractList l) {
        boolean removed = c.remove("b");
        Iterator it = l.iterator();
        Object first = it.next();
        ListIterator li = l.listIterator();
        li.next();
        li.set("z");
        return Fix.of(removed, c.contains("b"), c.size(), first, l, l.subList(0, 1));
    }

    /** toArray of every kind of collection, into arrays too small, exact, too large and of a wrong type. */
    static String typedArrays() {
        java.util.Map map = new java.util.HashMap();
        map.put("k", "v");
        java.util.Hashtable table = new java.util.Hashtable(map);
        java.util.List one = new ArrayList(map.keySet());
        java.util.Collection[] all = {one, new java.util.LinkedList(one), new java.util.Vector(one), new java.util.Stack(),
            new java.util.HashSet(one), new java.util.LinkedHashSet(one), new java.util.TreeSet(one), map.keySet(), map.values(),
            table.keySet(), table.values(), new java.util.TreeMap(map).keySet(), new java.util.TreeMap(map).values(),
            new java.util.LinkedHashMap(map).keySet(), new java.util.IdentityHashMap(map).keySet(),
            new java.util.IdentityHashMap(map).values(), new java.util.WeakHashMap(map).keySet(), java.util.Arrays.asList(new String[] {"k"}),
            java.util.Collections.singleton("k"), java.util.Collections.singletonList("k"), java.util.Collections.EMPTY_SET,
            java.util.Collections.EMPTY_LIST, java.util.Collections.nCopies(1, "k"), java.util.Collections.unmodifiableSet(map.keySet()),
            java.util.Collections.synchronizedCollection(map.values()), one.subList(0, 1), new java.util.Vector(one).subList(0, 1)};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            final java.util.Collection c = all[i];
            String[] large = {"1", "2", "3"};
            String[] exact = new String[c.size()];
            Object[] small = c.toArray(new String[0]);
            out.append(small.getClass().getName()).append(small.length).append(c.toArray(exact) == exact)
                    .append(c.toArray(large) == large).append(large[0]).append(large[1]).append(large[2])
                    .append(c.toArray().getClass() == Object[].class);
            if (c.size() > 0) {
                out.append(Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return c.toArray(new Integer[0]);
                    }
                }));
            }
            out.append(' ');
        }
        java.util.Map.Entry[] entries = (java.util.Map.Entry[]) map.entrySet().toArray(new java.util.Map.Entry[0]);
        Object[] nested = {new Comparable[] {"x", null}};
        out.append(java.util.Arrays.deepToString(nested)).append(java.util.Arrays.deepHashCode(nested))
                .append(java.util.Arrays.deepEquals(nested, new Object[] {new Comparable[] {"x", null}}));
        return out.append(entries[0].getKey()).append(table.entrySet().toArray(new java.util.Map.Entry[0]).length).toString();
    }

    static String abstractOwners() {
        StringBuffer out = new StringBuffer();
        List[] all = each();
        for (int i = 0; i < all.length; i++) {
            abc(all[i]);
            out.append(throughAbstract((AbstractCollection) all[i], (AbstractList) all[i])).append(';');
        }
        return out.toString();
    }

    static String bulk() {
        StringBuffer out = new StringBuffer();
        List[] all = each();
        for (int i = 0; i < all.length; i++) {
            List l = abc(all[i]);
            l.addAll(1, Arrays.asList(new Object[] {"x", "y"}));
            out.append(l).append(l.containsAll(Arrays.asList(new Object[] {"x", "c"})));
            l.removeAll(Arrays.asList(new Object[] {"x", "a"}));
            out.append(l);
            l.retainAll(Arrays.asList(new Object[] {"y", "c"}));
            out.append(l).append(l.equals(Arrays.asList(new Object[] {"y", "c"}))).append(l.hashCode()).append(';');
        }
        return out.toString();
    }

    static String listIterators() {
        StringBuffer out = new StringBuffer();
        List[] all = each();
        for (int i = 0; i < all.length; i++) {
            List l = abc(all[i]);
            ListIterator it = l.listIterator();
            it.add("0");
            out.append(it.nextIndex()).append(it.previousIndex()).append(it.next());
            it.set("A");
            out.append(it.hasPrevious()).append(it.previous()).append(it.previousIndex());
            it.remove();
            while (it.hasNext()) {
                out.append(it.next());
            }
            it.add("end");
            out.append(l).append(Fix.thrown(new Fix.Step() {
                public Object run() throws Exception {
                    it.set("x");
                    return null;
                }
            })).append(';');
        }
        return out.toString();
    }

    static String arrayList() {
        ArrayList l = new ArrayList(abc(new LinkedList()));
        l.ensureCapacity(100);
        l.trimToSize();
        l.add("d");
        Object[] small = l.toArray(new String[0]);
        Object[] big = l.toArray(new String[] {"1", "2", "3", "4", "5", "6"});
        ArrayList copy = (ArrayList) l.clone();
        copy.clear();
        return Fix.of(l, small.length, small.getClass(), big[4], big[5], copy, l.size(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new ArrayList(-1);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new ArrayList((Collection) null);
                    }
                }));
    }

    static String vector() {
        Vector v = new Vector(2, 3);
        abc(v);
        v.setElementAt("B", 1);
        v.insertElementAt("i", 0);
        String[] into = new String[5];
        v.copyInto(into);
        String before = Fix.of(v, v.firstElement(), v.lastElement(), v.capacity(), v.indexOf("c", 2), v.lastIndexOf("c"),
                into[3], into[4], v.remove(0));
        v.removeAllElements();
        return Fix.of(before, v.size(), v.isEmpty(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return v.firstElement();
            }
        }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        v.setElementAt("x", 0);
                        return null;
                    }
                }));
    }

    static String linkedList() {
        LinkedList l = new LinkedList(Arrays.asList(new Object[] {"b", "a"}));
        l.addFirst("z");
        return Fix.of(l, l.getFirst(), l.removeLast(), l.lastIndexOf("b"));
    }

    static String collections() {
        List l = new ArrayList(Arrays.asList(new Object[] {"c", "a", "b"}));
        Collections.sort(l);
        String sorted = String.valueOf(l);
        int at = Collections.binarySearch(l, "b");
        Collections.reverse(l);
        Collections.swap(l, 0, 2);
        return Fix.of(sorted, at, Collections.binarySearch(l, "zz"), l, Collections.max(l), Collections.min(l),
                Collections.nCopies(2, "n"), Collections.singletonList("s"), Collections.singleton("t"),
                Collections.singletonMap("k", "v"), Collections.list(Collections.enumeration(l)),
                Collections.max(l, Collections.reverseOrder()));
    }

    static String unmodifiable() {
        List l = Collections.unmodifiableList(abc(new ArrayList()));
        Iterator it = l.iterator();
        it.next();
        return Fix.of(l, l.get(1), l.equals(abc(new LinkedList())), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return l.add("x");
            }
        }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return l.set(0, "x");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        it.remove();
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return Collections.EMPTY_LIST.add("x");
                    }
                }), Collections.synchronizedList(abc(new ArrayList())));
    }

    static String arrays() {
        int[] i = {3, 1, 2, 0};
        Arrays.sort(i, 1, 4);
        byte[] b = new byte[3];
        Arrays.fill(b, (byte) 7);
        boolean[] z = new boolean[3];
        Arrays.fill(z, 1, 2, true);
        long[] j = new long[2];
        Arrays.fill(j, 5L);
        double[] d = new double[1];
        Arrays.fill(d, 0.5);
        String[] s = {"b", "a", "c"};
        Arrays.sort(s, 0, 2);
        return Fix.of(i[0], i[1], i[3], b[2], z[0], z[1], z[2], j[1], d[0], Arrays.asList(s),
                Arrays.equals(new int[] {1, 2}, new int[] {1, 2}), Arrays.equals(new char[] {'a'}, new char[] {'b'}),
                Arrays.equals(new Object[] {"a", null}, new Object[] {"a", null}), Arrays.equals((int[]) null, null),
                Arrays.equals(new double[] {Double.NaN}, new double[] {Double.NaN}),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return Arrays.asList(s).add("x");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        Arrays.sort(i, 3, 9);
                        return null;
                    }
                }));
    }

    static class Range extends AbstractList {
        public Object get(int i) {
            return new Integer(i * i);
        }

        public int size() {
            return 4;
        }
    }

    static String ownSubclass() {
        List r = new Range();
        return Fix.of(r, r.contains(new Integer(9)), r.indexOf(new Integer(4)), r.subList(1, 3), r.toArray().length,
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return r.add("x");
                    }
                }), new ArrayList(r));
    }
}
