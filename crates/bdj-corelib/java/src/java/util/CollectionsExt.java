package java.util;

import java.io.Serializable;

/** The Collections members that need no native support; the class delegates to these. */
final class CollectionsExt {
    private CollectionsExt() {}

    static final List EMPTY_LIST = new ReadOnly.ListView(new ArrayList(0));
    static final Set EMPTY_SET = new ReadOnly.SetView(new HashSet());
    static final Map EMPTY_MAP = new ReadOnly.MapView(new HashMap());

    static List emptyList() {
        return EMPTY_LIST;
    }

    static Set emptySet() {
        return EMPTY_SET;
    }

    static Map emptyMap() {
        return EMPTY_MAP;
    }

    static Collection unmodifiableCollection(Collection c) {
        return new ReadOnly.Items(c);
    }

    static List unmodifiableList(List list) {
        return new ReadOnly.ListView(list);
    }

    static Set unmodifiableSet(Set s) {
        return new ReadOnly.SetView(s);
    }

    static Map unmodifiableMap(Map m) {
        return new ReadOnly.MapView(m);
    }

    static Collection synchronizedCollection(Collection c) {
        return new Locked.Items(c, null);
    }

    static List synchronizedList(List list) {
        return new Locked.ListView(list, null);
    }

    static Set synchronizedSet(Set s) {
        return new Locked.SetView(s, null);
    }

    static Map synchronizedMap(Map m) {
        return new LockedMap(m, null);
    }

    static SortedMap synchronizedSortedMap(SortedMap m) {
        return new LockedMap.Sorted(m, null);
    }

    static SortedSet synchronizedSortedSet(SortedSet s) {
        return new Locked.SortedSetView(s, null);
    }

    static SortedMap unmodifiableSortedMap(SortedMap m) {
        return new ReadOnlySorted.MapView(m);
    }

    static SortedSet unmodifiableSortedSet(SortedSet s) {
        return new ReadOnlySorted.SetView(s);
    }

    static Set singleton(Object o) {
        Set s = new HashSet();
        s.add(o);
        return new ReadOnly.SetView(s);
    }

    static List singletonList(Object o) {
        return nCopies(1, o);
    }

    static Map singletonMap(Object key, Object value) {
        Map m = new HashMap();
        m.put(key, value);
        return new ReadOnly.MapView(m);
    }

    static List nCopies(int n, Object o) {
        if (n < 0) {
            throw new IllegalArgumentException("List length = " + n);
        }
        Object[] items = new Object[n];
        Arrays.fill(items, o);
        return new ReadOnly.ListView(Arrays.asList(items));
    }

    static void reverse(List list) {
        for (int i = 0, j = list.size() - 1; i < j; i++, j--) {
            swap(list, i, j);
        }
    }

    static void swap(List list, int i, int j) {
        list.set(i, list.set(j, list.get(i)));
    }

    static void fill(List list, Object o) {
        for (int i = 0; i < list.size(); i++) {
            list.set(i, o);
        }
    }

    static void copy(List dest, List src) {
        if (src.size() > dest.size()) {
            throw new IndexOutOfBoundsException("Source does not fit in dest");
        }
        for (int i = 0; i < src.size(); i++) {
            dest.set(i, src.get(i));
        }
    }

    private static int compare(Object a, Object b, Comparator c) {
        return c == null ? ((Comparable) a).compareTo(b) : c.compare(a, b);
    }

    static Object min(Collection c) {
        return min(c, null);
    }

    static Object min(Collection c, Comparator order) {
        Iterator it = c.iterator();
        Object best = it.next();
        while (it.hasNext()) {
            Object e = it.next();
            if (compare(e, best, order) < 0) {
                best = e;
            }
        }
        return best;
    }

    static Object max(Collection c) {
        return max(c, null);
    }

    static Object max(Collection c, Comparator order) {
        Iterator it = c.iterator();
        Object best = it.next();
        while (it.hasNext()) {
            Object e = it.next();
            if (compare(e, best, order) > 0) {
                best = e;
            }
        }
        return best;
    }

    static int binarySearch(List list, Object key) {
        return binarySearch(list, key, null);
    }

    static int binarySearch(List list, Object key, Comparator order) {
        int low = 0;
        int high = list.size() - 1;
        while (low <= high) {
            int mid = (low + high) >>> 1;
            int c = compare(list.get(mid), key, order);
            if (c < 0) {
                low = mid + 1;
            } else if (c > 0) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static Enumeration enumeration(final Collection c) {
        final Iterator it = c.iterator();
        return new Enumeration() {
            public boolean hasMoreElements() {
                return it.hasNext();
            }

            public Object nextElement() {
                return it.next();
            }
        };
    }

    static ArrayList list(Enumeration e) {
        ArrayList out = new ArrayList();
        while (e.hasMoreElements()) {
            out.add(e.nextElement());
        }
        return out;
    }

    static void rotate(List list, int distance) {
        int n = list.size();
        if (n == 0) {
            return;
        }
        Object[] items = list.toArray();
        int shift = (distance % n + n) % n;
        for (int i = 0; i < n; i++) {
            list.set((i + shift) % n, items[i]);
        }
    }

    static void shuffle(List list) {
        shuffle(list, new Random());
    }

    static void shuffle(List list, Random rnd) {
        for (int i = list.size(); i > 1; i--) {
            swap(list, i - 1, rnd.nextInt(i));
        }
    }

    static int frequency(Collection c, Object o) {
        int n = 0;
        for (Iterator it = c.iterator(); it.hasNext();) {
            if (KeyValue.same(o, it.next())) {
                n++;
            }
        }
        return n;
    }

    static boolean disjoint(Collection a, Collection b) {
        for (Iterator it = a.iterator(); it.hasNext();) {
            if (b.contains(it.next())) {
                return false;
            }
        }
        return true;
    }

    static boolean addAll(Collection c, Object[] elements) {
        boolean changed = false;
        for (int i = 0; i < elements.length; i++) {
            changed |= c.add(elements[i]);
        }
        return changed;
    }

    static int indexOfSubList(List source, List target) {
        int last = source.size() - target.size();
        for (int i = 0; i <= last; i++) {
            if (source.subList(i, i + target.size()).equals(target)) {
                return i;
            }
        }
        return -1;
    }

    static int lastIndexOfSubList(List source, List target) {
        for (int i = source.size() - target.size(); i >= 0; i--) {
            if (source.subList(i, i + target.size()).equals(target)) {
                return i;
            }
        }
        return -1;
    }

    static boolean replaceAll(List list, Object oldVal, Object newVal) {
        boolean changed = false;
        for (int i = 0; i < list.size(); i++) {
            if (KeyValue.same(oldVal, list.get(i))) {
                list.set(i, newVal);
                changed = true;
            }
        }
        return changed;
    }

    private static class Reversed implements Comparator, Serializable {
        static final Comparator NATURAL = new Reversed(null);
        private final Comparator order;

        Reversed(Comparator order) {
            this.order = order;
        }

        public int compare(Object a, Object b) {
            return order == null ? ((Comparable) b).compareTo(a) : order.compare(b, a);
        }

        private Object readResolve() {
            return order == null ? NATURAL : this;
        }
    }

    static Comparator reverseOrder() {
        return Reversed.NATURAL;
    }

    static Comparator reverseOrder(Comparator order) {
        return order == null ? Reversed.NATURAL : new Reversed(order);
    }
}
