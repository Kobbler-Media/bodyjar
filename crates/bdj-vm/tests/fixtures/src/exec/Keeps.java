package exec;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.LinkedList;
import java.util.Map;
import java.util.StringTokenizer;
import java.util.TreeMap;
import java.util.Vector;

/** Objects that only Rust code refers to while Java code runs. */
public class Keeps {
    static class Slow {
        static int made = churn();

        static String same(String s) {
            return s;
        }
    }

    static int churn() {
        int n = 0;
        for (int i = 0; i < 3000; i++) {
            n += new int[4].length;
        }
        return n;
    }

    /** Makes an object, calls {@link #churn} through {@link #back}, returns the object. */
    static native String hold(Keeps back);

    /** As {@link #hold}, but gets the object out of the array first and clears it there. */
    static native String take(Keeps back, String[] from);

    static native int walk(Object[] all);

    void back() {
        churn();
    }

    static String natives() {
        String[] from = {new StringBuffer("ta").append("ken").toString()};
        return hold(new Keeps()) + take(new Keeps(), from) + from[0];
    }

    /** The argument is on this frame's stack only while the class of the callee starts. */
    static String stacked() {
        return Slow.same(new StringBuffer("sta").append("cked").toString());
    }

    private static final int MANY = 1000000;

    private static String[] strings(int n) {
        String[] all = new String[n];
        for (int i = 0; i < n; i++) {
            all[i] = Integer.toString(i * 7919 % n);
        }
        return all;
    }

    /** One bulk operation of the library over many objects. */
    static int bulk(int operation) {
        String[] all = strings(operation < 2 ? MANY : operation == 11 ? 5000 : 50000);
        Object[] into = new Object[all.length];
        switch (operation) {
            case 0:
                System.arraycopy(all, 0, into, 0, all.length);
                System.arraycopy(into, 0, all, 0, all.length);
                return all.length;
            case 1:
                return all.clone().length;
            case 2:
                return new ArrayList(Arrays.asList(all)).toArray(new String[0]).length;
            case 3:
                Vector v = new Vector(Arrays.asList(all));
                v.copyInto(into);
                return v.indexOf("nowhere") + 1 + into.length;
            case 4:
                Arrays.fill(into, all[1]);
                return Arrays.equals(into, all) ? 0 : into.length;
            case 5:
                return Arrays.asList(all).hashCode() == 0 ? 0 : all.length;
            case 6:
                Collections.reverse(Arrays.asList(all));
                return all.length;
            case 7:
                LinkedList l = new LinkedList(Arrays.asList(all));
                return l.toArray().length;
            case 8:
                Arrays.sort(all);
                return all.length;
            case 9:
                Collections.sort(Arrays.asList(all), Collections.reverseOrder());
                return all.length;
            case 10:
                Map m = new HashMap();
                for (int i = 0; i < all.length; i++) {
                    m.put(all[i], all[i]);
                }
                return new HashMap(m).keySet().toArray().length + new Hashtable(m).size() + new TreeMap(m).size();
            case 11:
                StringBuffer b = new StringBuffer();
                for (int i = 0; i < all.length; i++) {
                    b.append(all[i]).append(',');
                }
                return b.toString().split(",").length + new StringTokenizer(b.toString(), ",").countTokens();
            default:
                return new HashSet(Arrays.asList(all)).size() + Arrays.asList(all).toString().length();
        }
    }

    static int filled() {
        Object[] all = new Object[1000000];
        for (int i = 0; i < all.length; i++) {
            all[i] = new Object();
        }
        return walk(all);
    }
}
