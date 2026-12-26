package fix;

import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.WeakHashMap;

/** A key that is missing against a key whose value is null. */
public class Nulls {
    private static final Comparator NULLS_FIRST = new Comparator() {
        public int compare(Object a, Object b) {
            return a == b ? 0 : a == null ? -1 : b == null ? 1 : ((Comparable) a).compareTo(b);
        }
    };

    private static Map[] maps(Object key, Object value) {
        Map[] all = {new HashMap(), new LinkedHashMap(), new LinkedHashMap(16, 0.75f, true), new TreeMap(NULLS_FIRST),
            new WeakHashMap(), new IdentityHashMap(), Collections.synchronizedMap(new HashMap()), new TreeMap()};
        for (int i = 0; i < all.length; i++) {
            if (key != null || i != all.length - 1) {
                all[i].put(key, value);
            }
        }
        return all;
    }

    static class Pair implements Map.Entry {
        private final Object key;
        private final Object value;

        Pair(Object key, Object value) {
            this.key = key;
            this.value = value;
        }

        public Object getKey() {
            return key;
        }

        public Object getValue() {
            return value;
        }

        public Object setValue(Object v) {
            throw new UnsupportedOperationException();
        }
    }

    static String equality() {
        Object[][] contents = {{"a", null}, {"b", null}, {"a", "x"}, {null, null}, {null, "x"}, {new Integer(1), null}};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < contents.length; i++) {
            Map[] mine = maps(contents[i][0], contents[i][1]);
            for (int k = 0; k < contents.length; k++) {
                Map[] theirs = maps(contents[k][0], contents[k][1]);
                for (int m = 0; m < mine.length; m++) {
                    for (int t = 0; t < theirs.length; t++) {
                        final Map a = mine[m];
                        final Map b = theirs[t];
                        String got = Fix.thrown(new Fix.Step() {
                            public Object run() {
                                return (a.equals(b) ? "e" : ".") + (a.keySet().equals(b.keySet()) ? "k" : ".")
                                        + (a.entrySet().equals(b.entrySet()) ? "n" : ".");
                            }
                        });
                        out.append(got.startsWith("returned ") ? got.substring(9) : got);
                    }
                }
                out.append(' ');
            }
        }
        Hashtable table = new Hashtable();
        table.put("a", "x");
        return out + "" + table.equals(maps("a", null)[0]) + maps("a", null)[0].equals(table) + maps("b", null)[0].equals(table)
                + table.equals(maps("a", "x")[0]) + maps(null, "x")[0].equals(table);
    }

    static String removal() {
        StringBuffer out = new StringBuffer();
        Object[] keys = {"a", null};
        for (int k = 0; k < keys.length; k++) {
            for (int step = 0; step < 14; step++) {
                Map[] all = maps(keys[k], null);
                for (int i = 0; i < all.length; i++) {
                    final Map m = all[i];
                    final Object key = keys[k];
                    final int what = step;
                    m.put("other", "value");
                    out.append(Fix.thrown(new Fix.Step() {
                        public Object run() {
                            Collection one = Collections.singleton(what == 8 || what == 9 ? null : key);
                            switch (what) {
                                case 0: return "" + m.keySet().remove(key) + m.keySet().remove(key);
                                case 1: return "" + m.values().remove(null) + m.values().remove(null);
                                case 2: return "" + m.entrySet().remove(new Pair(key, null)) + m.entrySet().remove(new Pair(key, null));
                                case 3: return "" + m.entrySet().remove(new Pair(key, "x")) + m.entrySet().remove(new Pair("no", null));
                                case 4: return "" + m.entrySet().contains(new Pair(key, null)) + m.entrySet().contains(new Pair("no", null));
                                case 5: return "" + m.remove(key) + m.remove(key);
                                case 6: return "" + m.keySet().removeAll(one);
                                case 7: return "" + m.keySet().retainAll(one);
                                case 8: return "" + m.values().removeAll(one);
                                case 9: return "" + m.values().retainAll(one);
                                case 10: return "" + m.values().contains(null) + m.keySet().contains(key) + m.keySet().contains("no");
                                case 11: return "" + m.containsKey(key) + m.containsKey("no") + m.containsValue(null) + m.get(key);
                                case 12: return "" + m.put(key, "now") + m.put(key, null) + m.put(key, null);
                                default: return "" + m.entrySet().remove("text") + m.entrySet().remove(null)
                                        + m.keySet().remove("no") + m.values().remove("no");
                            }
                        }
                    })).append(m.size()).append(' ');
                }
            }
        }
        return out.toString();
    }

    static String sets() {
        Set[] all = new Set[12];
        for (int i = 0; i < 2; i++) {
            Object only = i == 0 ? null : "a";
            all[i * 6] = new HashSet(Collections.singleton(only));
            all[i * 6 + 1] = new LinkedHashSet(Collections.singleton(only));
            all[i * 6 + 2] = new TreeSet(NULLS_FIRST);
            all[i * 6 + 2].add(only);
            all[i * 6 + 3] = Collections.singleton(only);
            all[i * 6 + 4] = new TreeSet(Arrays.asList(new Object[] {"b"}));
            all[i * 6 + 5] = new HashSet(Collections.singleton(new Integer(3)));
        }
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            for (int k = 0; k < all.length; k++) {
                out.append(all[i].equals(all[k]) ? 'e' : '.');
            }
            if (i != 3 && i != 9) {
                final Set s = all[i];
                out.append(s.hashCode()).append(Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return "" + s.remove("a") + s.remove("a") + s.add("a") + s.add("a") + s;
                    }
                })).append(Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return "" + s.remove(null) + s.add(null) + s.add(null) + s.contains(null) + s;
                    }
                }));
            }
            out.append(' ');
        }
        return out.toString();
    }
}
