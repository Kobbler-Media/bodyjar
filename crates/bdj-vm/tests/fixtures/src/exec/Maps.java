package exec;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.Properties;
import java.util.StringTokenizer;
import java.util.WeakHashMap;

// The java.util maps and utilities. Expected orders are the JDK's.
public class Maps {

    // The stub Object declares no toString, so join through StringBuilder.append(Object).

    private static String ks(Collection<?> c) {
        StringBuilder sb = new StringBuilder();
        for (Object o : c) {
            sb.append(o);
            sb.append(',');
        }
        return sb.toString();
    }

    private static String ke(Enumeration<?> e) {
        StringBuilder sb = new StringBuilder();
        while (e.hasMoreElements()) {
            sb.append(e.nextElement());
            sb.append(',');
        }
        return sb.toString();
    }

    private static String ents(Map<String, String> m) {
        StringBuilder sb = new StringBuilder();
        for (Map.Entry<String, String> e : m.entrySet()) {
            sb.append(e.getKey());
            sb.append('=');
            sb.append(e.getValue());
            sb.append(',');
        }
        return sb.toString();
    }

    public static int hmOrder() {
        int r = 0;
        HashMap<String, String> m1 = new HashMap<String, String>();
        String letters = "abcdefghijklmn";
        for (int i = 0; i < letters.length(); i++) {
            m1.put(letters.substring(i, i + 1), String.valueOf(i));
        }
        if (ks(m1.keySet()).equals("a,b,c,d,e,f,g,h,i,j,k,l,m,n,")) r |= 1;
        HashMap<String, String> m2 = new HashMap<String, String>();
        m2.put("Aa", "1");
        m2.put("BB", "2");
        m2.put("zz", "3");
        if (ents(m2).equals("Aa=1,BB=2,zz=3,")) r |= 2;
        HashMap<String, String> m3 = new HashMap<String, String>();
        m3.put("Aa", "1");
        m3.put("BB", "2");
        m3.remove("Aa");
        if (ents(m3).equals("BB=2,")) r |= 4;
        HashMap<String, String> m4 = new HashMap<String, String>();
        m4.put(null, "0");
        m4.put("a", "1");
        m4.put("b", "2");
        if (ks(m4.keySet()).equals("null,a,b,")) r |= 8;
        HashMap<String, String> m5 = new HashMap<String, String>();
        m5.put("Aa", "1");
        m5.put("BB", "2");
        m5.remove("BB");
        m5.put("Cc", "3");
        if (ents(m5).equals("Aa=1,Cc=3,")) r |= 16;
        HashMap<String, String> src = new HashMap<String, String>();
        src.put("a", "1");
        src.put("b", "2");
        HashMap<String, String> dst = new HashMap<String, String>();
        dst.put("z", "0");
        dst.putAll(src);
        if (ks(dst.keySet()).equals("a,b,z,")) r |= 32;
        HashMap<String, String> m7 = new HashMap<String, String>();
        m7.put("a", "1");
        m7.put("b", "2");
        m7.put("c", "3");
        if (ks(m7.values()).equals("1,2,3,")) r |= 64;
        HashMap<String, String> m8 = new HashMap<String, String>();
        for (int i = 0; i < 12; i++) {
            m8.put(letters.substring(i, i + 1), "v");
        }
        if (ks(m8.keySet()).equals("a,b,c,d,e,f,g,h,i,j,k,l,")) r |= 128;
        m8.put("m", "v");
        if (ks(m8.keySet()).equals("a,b,c,d,e,f,g,h,i,j,k,l,m,")) r |= 256;
        HashMap<String, String> m11 = new HashMap<String, String>();
        m11.put("a", "1");
        m11.put("b", "2");
        m11.put("c", "3");
        Iterator<Map.Entry<String, String>> it = m11.entrySet().iterator();
        it.next();
        it.next();
        it.remove();
        if (ks(m11.keySet()).equals("a,c,")) r |= 512;
        WeakHashMap<String, String> w = new WeakHashMap<String, String>();
        w.put("a", "1");
        w.put("b", "2");
        if (w.size() == 2 && "1".equals(w.get("a"))
            && "1".equals(w.remove("a")) && w.size() == 1
            && w.containsKey("b")) {
            r |= 1024;
        }
        return r;
    }

    public static int htOrder() {
        int r = 0;
        Hashtable<String, String> ht = new Hashtable<String, String>();
        ht.put("y", "1");
        ht.put("x230", "2");
        ht.put("pad0", "3");
        ht.put("pad1", "4");
        ht.put("pad2", "5");
        ht.put("pad3", "6");
        ht.put("pad4", "7");
        if (ke(ht.keys()).equals("pad4,pad3,pad2,pad1,pad0,x230,y,")) r |= 1;
        ht.put("pad5", "8");
        ht.put("pad6", "9");
        if (ke(ht.keys()).equals("pad6,y,x230,pad5,pad4,pad3,pad2,pad1,pad0,")) r |= 2;
        Hashtable<String, String> t8 = new Hashtable<String, String>();
        t8.put("a", "1");
        t8.put("b", "2");
        if (ke(t8.elements()).equals("2,1,")) r |= 4;
        Hashtable<String, String> t9 = new Hashtable<String, String>();
        t9.put("a", "1");
        t9.put("b", "2");
        Enumeration<String> e9 = t9.keys();
        String first = e9.nextElement();
        t9.put("c", "3");
        String second = e9.nextElement();
        t9.remove("a");
        String third = e9.nextElement();
        boolean exhausted = false;
        try {
            e9.nextElement();
        } catch (NoSuchElementException x) {
            exhausted = true;
        }
        if ("b".equals(first) && "a".equals(second) && "c".equals(third)
            && exhausted) {
            r |= 8;
        }
        if (t9.contains("b") && !t9.contains("zz") && t9.size() == 2
            && !t9.isEmpty()) {
            r |= 16;
        }
        return r;
    }

    public static int mapBasics() {
        int r = 0;
        HashMap<String, String> m = new HashMap<String, String>();
        String old = m.put("a", "1");
        if (old == null) r |= 1;
        m.put("a", "2");
        if ("2".equals(m.get("a")) && "2".equals(old)) r |= 2;
        if (m.containsKey("a") && !m.containsKey("z")) r |= 4;
        if (m.containsValue("2") && !m.containsValue("9")) r |= 8;
        m.put("n", null);
        if (m.get("n") == null && m.containsValue(null)) r |= 16;
        if ("2".equals(m.remove("a")) && m.remove("zz") == null) r |= 32;
        if (m.size() == 1 && !m.isEmpty()) r |= 64;
        m.clear();
        if (m.size() == 0 && m.isEmpty()) r |= 128;
        if (!m.containsKey(null)) r |= 256;
        return r;
    }

    public static int htBasics() {
        int r = 0;
        Hashtable<String, String> ht = new Hashtable<String, String>();
        String old = ht.put("a", "1");
        if (old == null) r |= 1;
        if ("1".equals(ht.put("a", "2")) && "2".equals(ht.get("a"))) r |= 2;
        if (ht.containsKey("a") && !ht.containsKey("z")) r |= 4;
        if (ht.contains("2") && !ht.contains("9")) r |= 8;
        if ("2".equals(ht.remove("a")) && ht.remove("zz") == null) r |= 16;
        if (ht.size() == 0 && ht.isEmpty()) r |= 32;
        return r;
    }

    public static int equalsContracts() {
        int r = 0;
        HashMap<String, String> m1 = new HashMap<String, String>();
        m1.put("a", "1");
        m1.put("b", "2");
        HashMap<String, String> m2 = new HashMap<String, String>();
        m2.put("b", "2");
        m2.put("a", "1");
        if (m1.equals(m2) && m2.equals(m1)) r |= 1;
        m2.put("c", "3");
        if (!m1.equals(m2)) r |= 2;
        if (m1.equals(null) || !m1.equals("x")) r |= 4;
        if (m1.hashCode() == m1.hashCode() && m1.equals(m2) == false) r |= 8;
        HashMap<String, String> h1 = new HashMap<String, String>();
        h1.put("a", "1");
        h1.put("b", "2");
        HashMap<String, String> h2 = new HashMap<String, String>();
        h2.put("b", "2");
        h2.put("a", "1");
        if (h1.hashCode() == h2.hashCode()) r |= 16;
        HashMap<String, String> e = new HashMap<String, String>();
        if (e.hashCode() == 0 && e.equals(new HashMap<String, String>())) r |= 32;
        HashSet<String> s1 = new HashSet<String>();
        s1.add("a");
        s1.add("b");
        HashSet<String> s2 = new HashSet<String>();
        s2.add("b");
        s2.add("a");
        if (s1.equals(s2) && s1.hashCode() == s2.hashCode()) r |= 64;
        s2.add("c");
        if (!s1.equals(s2) && s1.size() == 2) r |= 128;
        HashMap<String, String> n1 = new HashMap<String, String>();
        n1.put(null, "0");
        HashMap<String, String> n2 = new HashMap<String, String>();
        n2.put(null, "0");
        if (n1.equals(n2) && n1.hashCode() == n2.hashCode()) r |= 256;
        return r;
    }

    public static int setSurface() {
        int r = 0;
        HashSet<String> s = new HashSet<String>();
        if (s.add("a") && !s.add("a") && s.size() == 1) r |= 1;
        s.add("b");
        s.add("c");
        if (s.contains("b") && !s.contains("z")) r |= 2;
        if (s.remove("a") && !s.remove("zz") && s.size() == 2) r |= 4;
        if (ks(s).equals("b,c,")) r |= 8;
        s.clear();
        if (s.isEmpty()) r |= 16;
        if (s.add(null) && s.contains(null) && s.size() == 1) r |= 32;
        return r;
    }

    public static int entryOps() {
        int r = 0;
        HashMap<String, String> m = new HashMap<String, String>();
        m.put("k", "v");
        Map.Entry<String, String> e = m.entrySet().iterator().next();
        if ("k".equals(e.getKey()) && "v".equals(e.getValue())) r |= 1;
        e.setValue("V");
        if ("V".equals(m.get("k"))) r |= 2;
        e.setValue(null);
        if (m.get("k") == null) r |= 4;
        HashMap<String, String> m2 = new HashMap<String, String>();
        m2.put("k", "V");
        Map.Entry<String, String> e2 = m2.entrySet().iterator().next();
        if (!e.equals(e2)) r |= 8;
        m.put("k", "V");
        if (e.equals(e2) && e.hashCode() == e2.hashCode()) r |= 16;
        m.put("k", null);
        if (e.hashCode() == ("k".hashCode())) r |= 32;
        return r;
    }

    public static int viewOps() {
        int r = 0;
        HashMap<String, String> m = new HashMap<String, String>();
        m.put("a", "1");
        m.put("b", "2");
        if (m.keySet() == m.keySet()) r |= 1;
        if (m.values() == m.values() && m.entrySet() == m.entrySet()) r |= 2;
        if (m.keySet().remove("a") && m.size() == 1) r |= 4;
        if (m.values().remove("2") && m.size() == 0) r |= 8;
        m.put("x", "1");
        m.put("y", "2");
        if (m.keySet().toArray().length == 2
            && m.entrySet().toArray().length == 2) {
            r |= 16;
        }
        Iterator<String> it = m.keySet().iterator();
        it.next();
        m.put("z", "3");
        boolean cme = false;
        try {
            it.next();
        } catch (java.util.ConcurrentModificationException x) {
            cme = true;
        }
        if (cme) r |= 32;
        Iterator<String> it2 = m.keySet().iterator();
        it2.next();
        m.put("x", "1b");
        String still = it2.next();
        if ("y".equals(still)) r |= 64;
        Iterator<Map.Entry<String, String>> it3 = m.entrySet().iterator();
        it3.next();
        it3.remove();
        it3.next();
        it3.remove();
        if (m.size() == 1) r |= 128;
        return r;
    }

    /** Built by hand: the VM cannot call toString through an interface that does not declare it. */
    private static String joinList(List<String> l) {
        StringBuilder sb = new StringBuilder("[");
        Iterator<String> it = l.iterator();
        while (it.hasNext()) {
            if (sb.length() > 1) sb.append(", ");
            sb.append(it.next());
        }
        return sb.append(']').toString();
    }

    public static int collStatics() {
        int r = 0;
        List<String> l = new ArrayList<String>();
        l.add("c");
        l.add("a");
        l.add("b");
        Collections.sort(l);
        if (joinList(l).equals("[a, b, c]")) r |= 1;
        List<String> stb = new ArrayList<String>();
        stb.add("b2");
        stb.add("a1");
        stb.add("b1");
        Collections.sort(stb);
        if (joinList(stb).equals("[a1, b1, b2]")) r |= 2;
        Collections.sort(l, Collections.reverseOrder());
        if (joinList(l).equals("[c, b, a]")) r |= 4;
        final HashMap<String, String> backing = new HashMap<String, String>();
        Map<String, String> sm = Collections.synchronizedMap(backing);
        sm.put("a", "1");
        if ("1".equals(backing.get("a")) && sm.size() == 1
            && sm.containsKey("a") && !sm.isEmpty()) {
            r |= 8;
        }
        Object old = sm.remove("a");
        if ("1".equals(old) && backing.size() == 0 && !sm.containsKey("a")) {
            r |= 16;
        }
        return r;
    }

    public static int bits() {
        int r = 0;
        java.util.BitSet bs = new java.util.BitSet(16);
        bs.set(3, true);
        bs.set(0, true);
        bs.set(100, true);
        if (bs.get(3) && !bs.get(4) && bs.get(100)) r |= 1;
        if (bs.cardinality() == 3) r |= 2;
        if (bs.size() == 128 && new java.util.BitSet().size() == 64
            && new java.util.BitSet(16).size() == 64) {
            r |= 4;
        }
        if (!bs.isEmpty() && new java.util.BitSet().isEmpty()) r |= 8;
        if (bs.toString().equals("{0, 3, 100}")) r |= 16;
        java.util.BitSet cl = (java.util.BitSet) bs.clone();
        if (cl.get(3) && cl.cardinality() == 3 && !cl.equals(new java.util.BitSet(16))) r |= 32;
        if (bs.equals(cl) && bs.equals(bs)) r |= 64;
        java.util.BitSet b2 = new java.util.BitSet();
        b2.set(5, true);
        b2.clear(5);
        if (!b2.get(5) && b2.isEmpty()) r |= 128;
        java.util.BitSet a = new java.util.BitSet();
        java.util.BitSet b = new java.util.BitSet();
        a.set(1, true);
        b.set(80, true);
        java.util.BitSet and = (java.util.BitSet) a.clone();
        and.and(b);
        java.util.BitSet or = (java.util.BitSet) a.clone();
        or.or(b);
        if (and.cardinality() == 0 && or.cardinality() == 2
            && or.size() == 128) {
            r |= 256;
        }
        java.util.BitSet nb = new java.util.BitSet();
        nb.set(4, true);
        nb.set(9, true);
        if (nb.nextSetBit(0) == 4 && nb.nextSetBit(5) == 9
            && nb.nextSetBit(10) == -1 && nb.nextClearBit(4) == 5) {
            r |= 512;
        }
        return r;
    }

    public static int dateBits() {
        int r = 0;
        java.util.Date d = new java.util.Date(1234567890123L);
        if (d.getTime() == 1234567890123L) r |= 1;
        d.setTime(42L);
        if (d.getTime() == 42L) r |= 2;
        if (new java.util.Date(7L).equals(new java.util.Date(7L))
            && !new java.util.Date(7L).equals(new java.util.Date(8L))) {
            r |= 4;
        }
        if (new java.util.Date(7L).hashCode() == new java.util.Date(7L).hashCode()) r |= 8;
        if (!new java.util.Date(7L).equals("x")) r |= 16;
        return r;
    }

    public static int stkBits() {
        int r = 0;
        StringTokenizer st = new StringTokenizer("a bb\tccc\ndddd");
        StringBuilder sb = new StringBuilder();
        while (st.hasMoreTokens()) {
            sb.append('[').append(st.nextToken()).append(']');
        }
        if (sb.toString().equals("[a][bb][ccc][dddd]")
            && new StringTokenizer("a bb").countTokens() == 2) {
            r |= 1;
        }
        StringTokenizer st2 = new StringTokenizer("a-b_c", "-_");
        StringBuilder sb2 = new StringBuilder();
        while (st2.hasMoreTokens()) {
            sb2.append('[').append(st2.nextToken()).append(']');
        }
        if (sb2.toString().equals("[a][b][c]")) r |= 2;
        if (new StringTokenizer("  a  b  ").countTokens() == 2) r |= 4;
        return r;
    }

    public static int propsBits() {
        int r = 0;
        Properties pr = new Properties();
        pr.setProperty("k", "v");
        if ("v".equals(pr.getProperty("k"))
            && pr.getProperty("nope") == null) {
            r |= 1;
        }
        if ("v".equals(pr.setProperty("k", "w")) && "w".equals(pr.getProperty("k"))) {
            r |= 2;
        }
        if (pr.put("raw", "1") == null && "1".equals(pr.get("raw"))
            && pr.size() == 2) {
            r |= 4;
        }
        return r;
    }

    public static int lattice() {
        int r = 0;
        HashMap<String, String> m = new HashMap<String, String>();
        if (m instanceof Map) r |= 1;
        HashSet<String> s = new HashSet<String>();
        if (s instanceof java.util.Set && s instanceof java.util.Collection) r |= 2;
        Hashtable<String, String> ht = new Hashtable<String, String>();
        if (ht instanceof Map) r |= 4;
        if (!(m instanceof java.util.Set) && !(s instanceof Map)) r |= 8;
        m.put("k", "v");
        java.util.Map.Entry<String, String> e = m.entrySet().iterator().next();
        if (e instanceof Map.Entry) r |= 16;
        return r;
    }

    public static int dedupSort() {
        List<String> xList = new ArrayList<String>();
        xList.add("b");
        xList.add("a");
        xList.add("b");
        xList.add("c");
        xList.add("a");
        HashSet<String> hs = new HashSet<String>();
        hs.addAll(xList);
        xList.clear();
        xList.addAll(hs);
        Collections.sort(xList);
        if (joinList(xList).equals("[a, b, c]")) return 1;
        return 0;
    }

    public static int faultHtNullKey() {
        Hashtable<String, String> ht = new Hashtable<String, String>();
        ht.put(null, "v");
        return 0;
    }

    public static int faultViewAdd() {
        HashMap<String, String> m = new HashMap<String, String>();
        m.put("a", "1");
        m.keySet().add("b");
        return 0;
    }

    public static int faultMapCme() {
        HashMap<String, String> m = new HashMap<String, String>();
        m.put("a", "1");
        Iterator<String> it = m.keySet().iterator();
        it.next();
        m.put("b", "2");
        it.next();
        return 0;
    }

    public static int faultEnumExhausted() {
        Hashtable<String, String> ht = new Hashtable<String, String>();
        ht.put("a", "1");
        Enumeration<?> e = ht.keys();
        e.nextElement();
        e.nextElement();
        return 0;
    }

    public static int faultStkExhausted() {
        StringTokenizer st = new StringTokenizer("a");
        st.nextToken();
        st.nextToken();
        return 0;
    }
}