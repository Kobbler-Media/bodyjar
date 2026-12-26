package fix;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.AbstractMap;
import java.util.AbstractSet;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Dictionary;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Set;
import java.util.StringTokenizer;

public class Maps {
    private static String sorted(Collection c) {
        List l = new ArrayList();
        for (Iterator it = c.iterator(); it.hasNext();) {
            l.add(String.valueOf(it.next()));
        }
        Collections.sort(l);
        return String.valueOf(l);
    }

    private static Map fill(Map m) {
        m.put("one", new Integer(1));
        m.put("two", new Integer(2));
        m.put("three", new Integer(3));
        return m;
    }

    static String sizedConstructors() {
        return Fix.of(fill(new HashMap(1)).size(), fill(new HashMap(100, 0.5f)).get("two"), fill(new Hashtable(1)).size(),
                fill(new Hashtable(5, 2f)).get("one"), new HashSet(7).size(), new HashSet(7, 0.9f).isEmpty(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new HashMap(-1);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new HashMap(1, 0f);
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new Hashtable(-1);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new HashSet(-1);
                    }
                }));
    }

    static String views() {
        StringBuffer out = new StringBuffer();
        Map[] maps = {new HashMap(), new Hashtable()};
        for (int i = 0; i < maps.length; i++) {
            Map m = fill(maps[i]);
            m.keySet().remove("one");
            for (Iterator it = m.entrySet().iterator(); it.hasNext();) {
                Map.Entry e = (Map.Entry) it.next();
                e.setValue(e.getKey() + "!");
            }
            out.append(sorted(m.keySet())).append(sorted(m.values())).append(sorted(m.entrySet()));
            out.append(m.equals(fill(new HashMap()))).append(fill(new Hashtable()).equals(fill(new HashMap())));
            out.append(m.keySet().contains("two")).append(m.containsValue("two!")).append(';');
        }
        return out.toString();
    }

    static String copies() {
        HashMap m = new HashMap(fill(new HashMap()));
        HashMap c = (HashMap) m.clone();
        c.remove("one");
        Hashtable h = new Hashtable(m);
        Hashtable hc = (Hashtable) h.clone();
        hc.clear();
        HashSet s = new HashSet(m.keySet());
        HashSet sc = (HashSet) s.clone();
        sc.add("four");
        return Fix.of(m.size(), c.size(), h.size(), hc.size(), s.size(), sc.size(), m.hashCode() == h.hashCode(),
                new HashMap(Collections.singletonMap("a", "b")), new Hashtable(Collections.singletonMap("a", "b")));
    }

    static String abstractOwners() {
        AbstractMap m = new HashMap();
        m.putAll(fill(new HashMap()));
        AbstractSet s = new HashSet(m.keySet());
        s.retainAll(Arrays.asList(new Object[] {"one", "two"}));
        Dictionary d = new Hashtable();
        d.put("k", "v");
        Enumeration e = d.keys();
        Set same = new HashSet(Arrays.asList(new Object[] {"two", "one"}));
        return Fix.of(m.size(), sorted(s), s.equals(same), s.hashCode() == same.hashCode(), d.get("k"), e.nextElement(),
                e.hasMoreElements());
    }

    static String unmodifiable() {
        Map m = Collections.unmodifiableMap(fill(new HashMap()));
        return Fix.of(m.get("one"), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return m.put("x", "y");
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return m.keySet().remove("one");
            }
        }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return m.entrySet().iterator().next() == null ? null : ((Map.Entry) m.entrySet().iterator().next()).setValue("x");
                    }
                }));
    }

    static String tokenizer() {
        StringTokenizer t = new StringTokenizer("a,b;c d", ",");
        StringTokenizer kept = new StringTokenizer("1+22", "+", true);
        return Fix.of(t.nextToken(), t.nextToken(";"), t.nextToken(" "), t.countTokens(), t.nextToken(),
                t.hasMoreTokens(), kept.countTokens(), kept.nextToken(), kept.nextToken(), kept.nextToken(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return kept.nextToken();
                    }
                }));
    }

    static String properties() throws Exception {
        Properties base = new Properties();
        base.setProperty("inherited", "yes");
        Properties p = new Properties(base);
        p.load(new ByteArrayInputStream("# c\nkey = v\\u00e9 1\nlong=a\\\n  b\nbare\n".getBytes("ISO-8859-1")));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        p.setProperty("a b", "= x\n");
        p.store(out, "header");
        Properties back = new Properties();
        back.load(new ByteArrayInputStream(out.toByteArray()));
        return Fix.of(p.getProperty("key"), p.getProperty("long"), p.getProperty("bare").length(),
                p.getProperty("none", "dflt"), p.getProperty("inherited"), p.get("inherited"),
                sorted(Collections.list(p.propertyNames())), back.equals(p), out.toString().startsWith("#header"));
    }
}
