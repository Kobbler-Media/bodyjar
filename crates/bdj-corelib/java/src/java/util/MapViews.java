package java.util;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;

/** Key and value views, equality and text shared by the maps that only define an entry set. */
final class MapViews {
    private MapViews() {}

    static void putAll(Map to, Map from) {
        for (Iterator it = from.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            to.put(e.getKey(), e.getValue());
        }
    }

    static void write(ObjectOutputStream out, Map m) throws IOException {
        out.writeInt(m.size());
        for (Iterator it = m.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            out.writeObject(e.getKey());
            out.writeObject(e.getValue());
        }
    }

    static void read(ObjectInputStream in, Map m) throws IOException, ClassNotFoundException {
        for (int n = in.readInt(); n > 0; n--) {
            Object key = in.readObject();
            m.put(key, in.readObject());
        }
    }

    static boolean equal(Map a, Object b) {
        try {
            return b == a || b instanceof Map && ((Map) b).size() == a.size() && sameEntries(a, (Map) b);
        } catch (ClassCastException e) {
            return false;
        } catch (NullPointerException e) {
            return false;
        }
    }

    private static boolean sameEntries(Map a, Map b) {
        for (Iterator it = a.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            Object key = e.getKey();
            Object value = e.getValue();
            Object other = b.get(key);
            if (value == null ? other != null || !b.containsKey(key) : !value.equals(other)) {
                return false;
            }
        }
        return true;
    }

    static String toString(Map m) {
        StringBuffer out = new StringBuffer("{");
        for (Iterator it = m.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            Object key = e.getKey();
            Object value = e.getValue();
            out.append(key == m ? "(this Map)" : String.valueOf(key)).append('=');
            out.append(value == m ? "(this Map)" : String.valueOf(value));
            if (it.hasNext()) {
                out.append(", ");
            }
        }
        return out.append('}').toString();
    }

    static class Keys extends AbstractSet {
        private final Map map;

        Keys(Map map) {
            this.map = map;
        }

        public int size() {
            return map.size();
        }

        public boolean contains(Object o) {
            return map.containsKey(o);
        }

        public boolean remove(Object o) {
            boolean had = map.containsKey(o);
            map.remove(o);
            return had;
        }

        public Iterator iterator() {
            return new Part(map.entrySet().iterator(), true);
        }

        public void clear() {
            map.clear();
        }
    }

    static class Values extends AbstractCollection {
        private final Map map;

        Values(Map map) {
            this.map = map;
        }

        public int size() {
            return map.size();
        }

        public Iterator iterator() {
            return new Part(map.entrySet().iterator(), false);
        }

        public void clear() {
            map.clear();
        }
    }

    static class Part implements Iterator {
        private final Iterator entries;
        private final boolean keys;

        Part(Iterator entries, boolean keys) {
            this.entries = entries;
            this.keys = keys;
        }

        public boolean hasNext() {
            return entries.hasNext();
        }

        public Object next() {
            Map.Entry e = (Map.Entry) entries.next();
            return keys ? e.getKey() : e.getValue();
        }

        public void remove() {
            entries.remove();
        }
    }
}
