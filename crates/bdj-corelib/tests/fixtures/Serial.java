package fix;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.Externalizable;
import java.io.IOException;
import java.io.InvalidObjectException;
import java.io.NotSerializableException;
import java.io.ObjectInput;
import java.io.ObjectInputStream;
import java.io.ObjectInputValidation;
import java.io.ObjectOutput;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamException;
import java.io.ObjectStreamField;
import java.io.OutputStream;
import java.io.Serializable;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.BitSet;
import java.util.Collections;
import java.util.Date;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.LinkedList;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.Stack;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.Vector;

public class Serial {
    static class Plain {
        int origin = 7;

        Plain() {
            origin++;
        }
    }

    static class Score extends Plain implements Serializable, Comparable {
        static int made;
        final String name;
        protected long points;
        private transient int cached = 9;
        public double ratio = 0.25;
        byte[] raw = {1, -2};
        Score rival;
        char grade = 'a';
        boolean best;

        Score(String name, long points) {
            this.name = name;
            this.points = points;
            made++;
        }

        public int compareTo(Object o) {
            return 0;
        }

        private static int helper(int[] a, String s) {
            return 0;
        }

        synchronized Object describe() {
            return name + points + cached + origin + ratio + raw.length + grade + best;
        }
    }

    static class Custom extends Score {
        private static final long serialVersionUID = 42;
        private transient int secret = 5;

        Custom() {
            super("custom", 3);
        }

        private void writeObject(ObjectOutputStream out) throws IOException {
            out.defaultWriteObject();
            out.writeInt(secret * 2);
            out.writeUTF("tail");
            out.writeObject(new Integer(secret));
            out.write(new byte[300]);
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            secret = in.readInt() / 2;
            String tail = in.readUTF();
            Object boxed = in.readObject();
            int left = in.available();
            in.skipBytes(300);
            points = secret + tail.length() + ((Integer) boxed).intValue() + left + in.read();
        }
    }

    static class Listed implements Serializable {
        private static final long serialVersionUID = 1;
        private static final ObjectStreamField[] serialPersistentFields = {
            new ObjectStreamField("total", Integer.TYPE), new ObjectStreamField("label", String.class)
        };
        private int half = 21;

        private void writeObject(ObjectOutputStream out) throws IOException {
            ObjectOutputStream.PutField f = out.putFields();
            f.put("total", half * 2);
            f.put("label", "t");
            out.writeFields();
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            ObjectInputStream.GetField f = in.readFields();
            half = f.get("total", 0) / 2 + ((String) f.get("label", null)).length() + (f.defaulted("total") ? 100 : 0);
        }
    }

    public static class Outside implements Externalizable {
        String text = "unset";

        public Outside() {}

        public void writeExternal(ObjectOutput out) throws IOException {
            out.writeUTF(text);
            out.writeObject(this);
        }

        public void readExternal(ObjectInput in) throws IOException, ClassNotFoundException {
            text = in.readUTF() + (in.readObject() == this);
        }
    }

    static class Single implements Serializable {
        private static final long serialVersionUID = 2;
        static final Single ONLY = new Single();

        private Object readResolve() throws ObjectStreamException {
            return ONLY;
        }
    }

    static class Stand implements Serializable {
        private static final long serialVersionUID = 3;

        private Object writeReplace() {
            return "replaced";
        }
    }

    static class Checked implements Serializable, ObjectInputValidation {
        private static final long serialVersionUID = 4;
        boolean valid = true;
        transient String seen = "";

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.registerValidation(this, 1);
            in.defaultReadObject();
        }

        public void validateObject() throws InvalidObjectException {
            if (!valid) {
                throw new InvalidObjectException("refused");
            }
            seen = "validated";
        }
    }

    static class Handler implements InvocationHandler, Serializable {
        private static final long serialVersionUID = 5;

        public Object invoke(Object proxy, Method m, Object[] args) {
            return "handled";
        }
    }

    private static byte[] write(Object... all) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        for (int i = 0; i < all.length; i++) {
            out.writeObject(all[i]);
        }
        out.close();
        return bytes.toByteArray();
    }

    private static Object read(byte[] data) throws Exception {
        return new ObjectInputStream(new ByteArrayInputStream(data)).readObject();
    }

    private static Object again(Object o) throws Exception {
        return read(write(o));
    }

    private static String hex(byte[] b) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < b.length; i++) {
            out.append(Integer.toHexString(b[i] & 0xff | 0x100).substring(1));
        }
        return out.toString();
    }

    static String declaredBytes() throws Exception {
        Score a = new Score("a", 10);
        a.rival = new Score("b", 1L << 40);
        a.rival.rival = a;
        return Fix.of(hex(write(a)), hex(write(new Custom())), hex(write(new Listed())), hex(write(new Outside())));
    }

    static String declaredObjects() throws Exception {
        Score a = new Score("a", 10);
        a.rival = new Score("b", 1L << 40);
        a.rival.rival = a;
        Score back = (Score) again(a);
        Custom custom = (Custom) again(new Custom());
        return Fix.of(back.describe(), back.rival.describe(), back.rival.rival == back, custom.points, custom.secret,
                custom.name, ((Listed) again(new Listed())).half, ((Outside) again(new Outside())).text,
                again(Single.ONLY) == Single.ONLY, again(new Stand()), ((Checked) again(new Checked())).seen);
    }

    static String boxes() throws Exception {
        Object[] all = {new Integer(-5), new Long(1L << 33), new Boolean(true), new Character('\u00e9'), new Byte((byte) 9),
            new Short((short) -300), new Float(1.5f), new Double(-0.1), "text \u20ac\0", null, String.class,
            Integer.TYPE, new int[][] {{1}, {2, 3}}, new String[] {"x", null, "x"}, new char[] {'q'}, new boolean[] {true}};
        Object[] back = (Object[]) again(all);
        return Fix.of(hex(write((Object) all)), Arrays.deepToString(back));
    }

    static String collections() throws Exception {
        Map entries = new LinkedHashMap();
        entries.put("volume", new Integer(7));
        entries.put("lang", "en");
        BitSet bits = new BitSet();
        bits.set(1);
        bits.set(70);
        Vector vector = new Vector(Arrays.asList(new Object[] {"v", "w"}));
        Stack stack = new Stack();
        stack.push("s");
        Object[] all = {new ArrayList(entries.keySet()), new LinkedList(entries.keySet()), new HashMap(), new Hashtable(entries),
            entries, new TreeMap(entries), new HashSet(Collections.singleton("one")), new LinkedHashSet(entries.keySet()),
            new TreeSet(entries.keySet()), vector, stack, new Date(86400000L), bits, new StringBuffer("sb")};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            Object back;
            try {
                back = again(all[i]);
            } catch (IOException e) {
                out.append(all[i].getClass()).append(e).append(' ');
                continue;
            }
            boolean same = i == all.length - 1 ? back.toString().equals("sb") : back.equals(all[i]);
            out.append(back.getClass() == all[i].getClass() && same).append(hex(write(all[i]))).append(' ');
        }
        return out.toString();
    }

    static String otherClasses() throws Exception {
        Properties p = new Properties();
        p.setProperty("k", "v");
        Locale french = (Locale) again(new Locale("fr", "CA"));
        IdentityHashMap same = new IdentityHashMap();
        same.put("a", "b");
        Runnable proxy = (Runnable) Proxy.newProxyInstance(Serial.class.getClassLoader(), new Class[] {Runnable.class},
                new Handler());
        TreeMap reversed = new TreeMap(Collections.reverseOrder());
        reversed.put("a", "1");
        reversed.put("b", "2");
        return Fix.of(((Properties) again(p)).getProperty("k"), french, french.equals(new Locale("fr", "CA")),
                ((Map) again(same)).size(), again(proxy).toString(), Proxy.isProxyClass(again(proxy).getClass()), again(reversed));
    }

    static String uids() {
        Class[] all = {Score.class, Plain.class, Custom.class, Comparable.class, int[].class, String[][].class, Object[].class,
            Score[].class, String.class, ArrayList.class, HashMap.class, HashSet.class, Hashtable.class, Vector.class,
            Stack.class, LinkedList.class, LinkedHashMap.class, LinkedHashSet.class, TreeMap.class, TreeSet.class, Date.class,
            BitSet.class, Integer.class, Number.class, Boolean.class, Character.class, StringBuffer.class, Properties.class,
            Locale.class, IdentityHashMap.class, Exception.class, IOException.class, Serializable.class};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            out.append(ObjectStreamClass.lookup(all[i])).append(' ');
        }
        return out.append(Arrays.asList(ObjectStreamClass.lookup(Score.class).getFields())).toString();
    }

    static String mixedStream() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        String shared = "shared";
        out.writeInt(1);
        out.writeObject(shared);
        out.writeUTF("u");
        out.writeObject(shared);
        out.reset();
        out.writeObject(shared);
        out.writeUnshared(shared);
        char[] many = new char[70000];
        Arrays.fill(many, 'z');
        out.writeObject(new String(many));
        out.writeDouble(2.5);
        out.close();
        final ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
        int first = in.readInt();
        Object one = in.readObject();
        String utf = in.readUTF();
        Object two = in.readObject();
        Object three = in.readObject();
        in.readUnshared();
        int length = ((String) in.readObject()).length();
        String early = Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return in.readObject();
            }
        });
        return Fix.of(first, one, utf, one == two, one == three, length, early, in.readDouble(), in.read(),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return in.readObject();
            }
        }), bytes.size());
    }

    static String faults() throws Exception {
        final byte[] good = write(new Score("a", 1));
        final byte[] changed = (byte[]) Arrays.copyOf(good, good.length);
        String text = new String(changed, "ISO-8859-1");
        changed[text.indexOf("Score") + 5] ^= 1;
        final byte[] renamed = (byte[]) Arrays.copyOf(good, good.length);
        renamed[text.indexOf("Score")] = 'X';
        final Checked invalid = new Checked();
        invalid.valid = false;
        String partial = "none";
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try {
            new ObjectOutputStream(bytes).writeObject(new Object[] {"x", new Plain()});
        } catch (NotSerializableException e) {
            partial = e.getMessage();
        }
        final byte[] aborted = bytes.toByteArray();
        return Fix.of(partial, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return read(changed);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return read(renamed);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return read(new byte[] {1, 2, 3, 4});
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return read(Arrays.copyOf(good, good.length - 3));
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return again(invalid);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return read(aborted);
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return write(new Thread());
            }
        }), ObjectStreamClass.lookup(Plain.class));
    }

    static String wrapped() throws Exception {
        java.rmi.MarshalledObject kept = new java.rmi.MarshalledObject("kept");
        java.security.PrivateKey key = java.security.KeyFactory.getInstance("RSA")
                .generatePrivate(new java.security.spec.PKCS8EncodedKeySpec(Keys.bytes(Keys.CA_KEY)));
        java.security.cert.Certificate ca = java.security.cert.CertificateFactory.getInstance("X.509")
                .generateCertificate(new ByteArrayInputStream(Keys.bytes(Keys.CA_CERTIFICATE)));
        java.security.Signature engine = java.security.Signature.getInstance("SHA1withRSA");
        java.security.SignedObject signed =
                (java.security.SignedObject) again(new java.security.SignedObject("signed", key, engine));
        java.beans.PropertyChangeListenerProxy proxy = new java.beans.PropertyChangeListenerProxy("p", null);
        return "" + again(kept).equals(kept) + ((java.rmi.MarshalledObject) again(kept)).get()
                + new java.rmi.MarshalledObject(null).get() + new java.rmi.MarshalledObject(null).hashCode() + signed.getObject()
                + signed.getAlgorithm() + signed.getSignature().length + signed.verify(ca.getPublicKey(), engine)
                + again(ca).equals(ca) + again(new Comparable[] {"x"}).getClass().getName() + ((java.util.EventListenerProxy) proxy).getListener();
    }

    static String hooks() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes) {
            {
                enableReplaceObject(true);
            }

            protected Object replaceObject(Object o) {
                return o instanceof Integer ? "int" + o : o;
            }

            protected void annotateClass(Class c) throws IOException {
                writeUTF("note");
            }
        };
        out.writeObject(new Object[] {new Integer(4), new Date(0)});
        out.close();
        final StringBuffer notes = new StringBuffer();
        ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray())) {
            {
                enableResolveObject(true);
            }

            protected Class resolveClass(ObjectStreamClass desc) throws IOException, ClassNotFoundException {
                notes.append(desc.getName()).append(readUTF());
                return super.resolveClass(desc);
            }

            protected Object resolveObject(Object o) {
                return o instanceof Date ? "date" : o;
            }
        };
        return Fix.of(Arrays.toString((Object[]) in.readObject()), notes);
    }
}
