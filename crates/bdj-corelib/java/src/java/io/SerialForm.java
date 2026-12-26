package java.io;

import java.util.ArrayList;
import java.util.BitSet;
import java.util.Collection;
import java.util.Date;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.LinkedList;
import java.util.Map;
import java.util.Vector;

/**
 * How the JDK serialises a class whose fields are different here. The plain form is for classes that only lack a
 * serialVersionUID.
 */
class SerialForm {
    private static final Map ALL = new HashMap();

    static {
        put("java.lang.Number", new SerialForm(-8742448824652078965L));
        put("java.lang.Byte", new SerialForm(-7183698231559129828L));
        put("java.lang.Short", new SerialForm(7515723908773894738L));
        put("java.lang.Integer", new SerialForm(1360826667806852920L));
        put("java.lang.Long", new SerialForm(4290774380558885855L));
        put("java.lang.Float", new SerialForm(-2671257302660747028L));
        put("java.lang.Double", new SerialForm(-9172774392245257468L));
        put("java.lang.Boolean", new SerialForm(-3665804199014368530L));
        put("java.lang.Character", new SerialForm(3786198910865385080L));
        put("java.lang.Throwable", new SerialForm(-3042686055658047285L));
        put("java.lang.Exception", new SerialForm(-3387516993124229948L));
        put("java.lang.String", new SerialForm(-6849794470754667710L));
        put("java.lang.Error", new SerialForm(4980196508277280342L));
        put("java.lang.RuntimeException", new SerialForm(-7034897190745766939L));
        put("java.io.IOException", new SerialForm(7818375828146090155L));
        put("java.lang.StringBuffer", new Chars(3388685877147921107L, true));
        put("java.lang.StringBuilder", new Chars(4383685877147921099L, false));
        put("java.util.ArrayList", new Items(8683452581122892189L, ArrayList.class));
        put("java.util.LinkedList", new Items(876323262645176354L, LinkedList.class));
        put("java.util.HashSet", new Items(-5024744406713321676L, HashSet.class));
        put("java.util.HashMap", new Entries(362498820763181265L, HashMap.class));
        put("java.util.Hashtable", new Entries(1421746759512286392L, Hashtable.class));
        put("java.util.Vector", new Elements());
        put("java.util.Date", new Time());
        put("java.util.BitSet", new Bits());
    }

    final long suid;

    SerialForm(long suid) {
        this.suid = suid;
    }

    private static void put(String name, SerialForm form) {
        ALL.put(name, form);
    }

    static SerialForm of(String name) {
        return (SerialForm) ALL.get(name);
    }

    /** Whether {@link #write} and {@link #read} stand in for the fields. */
    boolean custom() {
        return false;
    }

    ObjectStreamField[] fields() {
        return ObjectStreamClass.NO_FIELDS;
    }

    void write(Object o, ObjectOutputStream out) throws IOException {}

    void read(Object o, ObjectInputStream in) throws IOException, ClassNotFoundException {}

    private abstract static class Custom extends SerialForm {
        Custom(long suid) {
            super(suid);
        }

        boolean custom() {
            return true;
        }
    }

    /** The size of the table the JDK would have needed for {@code size} entries. */
    static int buckets(int size, int initial, boolean odd) {
        int n = initial;
        while (size > (int) (n * 0.75f)) {
            n = odd ? n * 2 + 1 : n * 2;
        }
        return n;
    }

    private static class Items extends Custom {
        private final Class type;

        Items(long suid, Class type) {
            super(suid);
            this.type = type;
        }

        ObjectStreamField[] fields() {
            return type == ArrayList.class
                    ? new ObjectStreamField[] {new ObjectStreamField("size", Integer.TYPE)}
                    : super.fields();
        }

        void write(Object o, ObjectOutputStream out) throws IOException {
            Collection c = (Collection) o;
            int size = c.size();
            if (type == ArrayList.class) {
                out.putFields().put("size", size);
                out.writeFields();
            }
            if (type == HashSet.class) {
                out.writeInt(buckets(size, 16, false));
                out.writeFloat(0.75f);
            }
            out.writeInt(size);
            for (Iterator it = c.iterator(); it.hasNext();) {
                out.writeObject(it.next());
            }
        }

        void read(Object o, ObjectInputStream in) throws IOException, ClassNotFoundException {
            ObjectStreamClass.construct(o instanceof LinkedHashSet ? LinkedHashSet.class : type, o);
            ObjectInputStream.GetField f = in.readFields();
            int size;
            if (type == ArrayList.class) {
                size = f.get("size", 0);
                in.readInt();
            } else {
                if (type == HashSet.class) {
                    in.readInt();
                    in.readFloat();
                }
                size = in.readInt();
            }
            while (size-- > 0) {
                ((Collection) o).add(in.readObject());
            }
        }
    }

    private static class Entries extends Custom {
        private final Class type;

        Entries(long suid, Class type) {
            super(suid);
            this.type = type;
        }

        ObjectStreamField[] fields() {
            return new ObjectStreamField[] {
                new ObjectStreamField("loadFactor", Float.TYPE), new ObjectStreamField("threshold", Integer.TYPE)
            };
        }

        void write(Object o, ObjectOutputStream out) throws IOException {
            Map m = (Map) o;
            boolean table = type == Hashtable.class;
            int buckets = buckets(m.size(), table ? 11 : 16, table);
            ObjectOutputStream.PutField f = out.putFields();
            f.put("loadFactor", 0.75f);
            f.put("threshold", table || m.size() > 0 ? (int) (buckets * 0.75f) : 0);
            out.writeFields();
            out.writeInt(buckets);
            out.writeInt(m.size());
            for (Iterator it = m.entrySet().iterator(); it.hasNext();) {
                Map.Entry e = (Map.Entry) it.next();
                out.writeObject(e.getKey());
                out.writeObject(e.getValue());
            }
        }

        void read(Object o, ObjectInputStream in) throws IOException, ClassNotFoundException {
            ObjectStreamClass.construct(type, o);
            in.readFields();
            in.readInt();
            for (int n = in.readInt(); n > 0; n--) {
                Object key = in.readObject();
                ((Map) o).put(key, in.readObject());
            }
        }
    }

    private static class Elements extends Custom {
        Elements() {
            super(-2767605614048989439L);
        }

        ObjectStreamField[] fields() {
            return new ObjectStreamField[] {
                new ObjectStreamField("capacityIncrement", Integer.TYPE),
                new ObjectStreamField("elementCount", Integer.TYPE),
                new ObjectStreamField("elementData", Object[].class)
            };
        }

        void write(Object o, ObjectOutputStream out) throws IOException {
            Vector v = (Vector) o;
            Object[] all = new Object[v.capacity()];
            v.copyInto(all);
            ObjectOutputStream.PutField f = out.putFields();
            f.put("elementCount", v.size());
            f.put("elementData", all);
            out.writeFields();
        }

        void read(Object o, ObjectInputStream in) throws IOException, ClassNotFoundException {
            ObjectStreamClass.construct(Vector.class, o);
            ObjectInputStream.GetField f = in.readFields();
            Object[] all = (Object[]) f.get("elementData", null);
            int count = f.get("elementCount", 0);
            if (all == null || count < 0 || count > all.length) {
                throw new StreamCorruptedException("Inconsistent vector internals");
            }
            for (int i = 0; i < count; i++) {
                ((Vector) o).addElement(all[i]);
            }
        }
    }

    private static class Time extends Custom {
        Time() {
            super(7523967970034938905L);
        }

        void write(Object o, ObjectOutputStream out) throws IOException {
            out.writeLong(((Date) o).getTime());
        }

        void read(Object o, ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            ((Date) o).setTime(in.readLong());
        }
    }

    private static class Bits extends Custom {
        Bits() {
            super(7997698588986878753L);
        }

        ObjectStreamField[] fields() {
            return new ObjectStreamField[] {new ObjectStreamField("bits", long[].class)};
        }

        void write(Object o, ObjectOutputStream out) throws IOException {
            BitSet set = (BitSet) o;
            long[] words = new long[(set.length() + 63) / 64];
            for (int i = set.length() - 1; i >= 0; i--) {
                if (set.get(i)) {
                    words[i / 64] |= 1L << i;
                }
            }
            out.putFields().put("bits", words);
            out.writeFields();
        }

        void read(Object o, ObjectInputStream in) throws IOException, ClassNotFoundException {
            ObjectStreamClass.construct(BitSet.class, o);
            long[] words = (long[]) in.readFields().get("bits", null);
            for (int i = 0; words != null && i < words.length * 64; i++) {
                if ((words[i / 64] >>> i & 1) != 0) {
                    ((BitSet) o).set(i);
                }
            }
        }
    }

    private static class Chars extends Custom {
        private final boolean asFields;

        Chars(long suid, boolean asFields) {
            super(suid);
            this.asFields = asFields;
        }

        ObjectStreamField[] fields() {
            return !asFields ? super.fields() : new ObjectStreamField[] {
                new ObjectStreamField("count", Integer.TYPE),
                new ObjectStreamField("shared", Boolean.TYPE),
                new ObjectStreamField("value", char[].class)
            };
        }

        void write(Object o, ObjectOutputStream out) throws IOException {
            String s = o.toString();
            char[] value = new char[asFields ? ((StringBuffer) o).capacity() : ((StringBuilder) o).capacity()];
            s.getChars(0, s.length(), value, 0);
            if (asFields) {
                ObjectOutputStream.PutField f = out.putFields();
                f.put("count", s.length());
                f.put("value", value);
                out.writeFields();
            } else {
                out.writeInt(s.length());
                out.writeObject(value);
            }
        }

        void read(Object o, ObjectInputStream in) throws IOException, ClassNotFoundException {
            if (asFields) {
                ObjectStreamClass.construct(StringBuffer.class, o);
                ObjectInputStream.GetField f = in.readFields();
                ((StringBuffer) o).append((char[]) f.get("value", null), 0, f.get("count", 0));
            } else {
                ObjectStreamClass.construct(StringBuilder.class, o);
                in.defaultReadObject();
                int count = in.readInt();
                ((StringBuilder) o).append((char[]) in.readObject(), 0, count);
            }
        }
    }
}
