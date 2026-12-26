package exec;

import java.util.HashMap;
import java.util.Vector;

/** Member lookup through interfaces, arrays as receivers, constants and class identity. */
public class Linkage {
    static StringBuffer log = new StringBuffer();

    static int mark(String who, int value) {
        log.append(who).append(' ');
        return value;
    }

    interface Top {
        int TOP = mark("Top", 100);
        int SAME = mark("Top", 101);
    }

    interface Left extends Top {
        int LEFT = mark("Left", 200);
    }

    interface Right {
        int RIGHT = mark("Right", 300);
    }

    static class Base implements Right {
        static int SAME = mark("Base", 400);
        static int BASE = mark("Base", 401);
        int inherited = 7;
    }

    static class Impl extends Base implements Left {
        static int OWN = mark("Impl", 500);
        static final String TEXT = "text";
        int own = 8;
    }

    interface Named {
        String NAME = "constant";
        int NUMBER = 42;
    }

    static class Quiet implements Named {
        public String toString() {
            return "quiet";
        }

        public int hashCode() {
            return 77;
        }

        public boolean equals(Object other) {
            return other instanceof Quiet;
        }
    }

    static String log() {
        return log.toString();
    }

    static int spin(int n) {
        for (int i = 0; i < n; i++) {
            log.length();
        }
        return Impl.OWN;
    }

    static final Object gate = new Object();
    static boolean parked;
    static boolean released;

    static String park() throws InterruptedException {
        synchronized (gate) {
            parked = true;
            while (!released) {
                gate.wait();
            }
        }
        return "released";
    }

    static String isParked() {
        synchronized (gate) {
            return String.valueOf(parked);
        }
    }

    static String release() {
        synchronized (gate) {
            released = true;
            gate.notifyAll();
        }
        return "done";
    }

    static Object impl() {
        return new Impl();
    }

    static Object quiet() {
        return new Quiet();
    }

    static Object impls() {
        return new Impl[2];
    }

    static boolean interned(Object s) {
        return s == "constant";
    }

    static String clones() {
        boolean[] z = {true, false};
        byte[] b = {1, 2};
        char[] c = {'a', 'b'};
        short[] s = {3, 4};
        int[] i = {5, 6, 7};
        long[] j = {8, 1L << 40};
        float[] f = {1.5f};
        double[] d = {2.5, 3.5};
        String[] t = {"x", null};
        Impl[] m = {new Impl(), null};
        int[][] n = {{1, 2}, {3}};
        boolean[] z2 = (boolean[]) z.clone();
        byte[] b2 = (byte[]) b.clone();
        char[] c2 = (char[]) c.clone();
        short[] s2 = (short[]) s.clone();
        int[] i2 = (int[]) i.clone();
        long[] j2 = (long[]) j.clone();
        float[] f2 = (float[]) f.clone();
        double[] d2 = (double[]) d.clone();
        String[] t2 = (String[]) t.clone();
        Impl[] m2 = (Impl[]) m.clone();
        int[][] n2 = (int[][]) n.clone();
        i[0] = 50;
        n[0] = null;
        return "" + z2[0] + z2[1] + b2[1] + c2[1] + s2[1] + i2[0] + i2.length + j2[1] + f2[0] + d2[1]
            + t2[0] + t2[1] + (m2[0] == m[0]) + m2.length + n2[0][1] + (n2[1] == n[1])
            + (i2 == i) + (m2.getClass() == m.getClass()) + new int[0].clone().length;
    }

    static String monitors() throws Exception {
        int[] a = new int[1];
        StringBuffer out = new StringBuffer();
        try {
            a.notify();
        } catch (IllegalMonitorStateException e) {
            out.append("unowned ");
        }
        synchronized (a) {
            a.notify();
            a.notifyAll();
            a.wait(1);
        }
        return out.append("done").toString();
    }

    static String objectMethods() {
        int[] a = new int[1];
        Object[] b = new Impl[0][0];
        return a.equals(a) + " " + a.equals(b) + " " + (a.hashCode() == System.identityHashCode(a)) + " "
            + a.toString().startsWith("[I@") + " " + b.toString().startsWith("[[Lexec.Linkage$Impl;@") + " "
            + a.getClass().getName() + " " + b.getClass().getName() + " " + "x".getClass().getName();
    }

    static String arraysInNatives() {
        int[] a = new int[1];
        Vector v = new Vector();
        v.add(new int[1]);
        v.add(a);
        HashMap m = new HashMap();
        m.put(a, "found");
        String shown = "" + (Object) a;
        return v.indexOf(a) + " " + m.get(a) + " " + m.get(new int[1]) + " " + shown.startsWith("[I@") + " "
            + String.valueOf((Object) a).equals(shown);
    }

    static String identities() throws Exception {
        Object[] made = new Impl[1];
        return (String.class == "x".getClass()) + " " + (Impl.class == new Impl().getClass()) + " "
            + (Impl[].class == made.getClass()) + " " + (String[].class == new String[0].getClass()) + " "
            + (int[][].class == new int[1][1].getClass()) + " "
            + (Class.forName("exec.Linkage$Impl") == Impl.class) + " "
            + (Impl[].class.getComponentType() == Impl.class) + " "
            + (Impl.class.getSuperclass() == Base.class) + " "
            + (Vector.class == new Vector().getClass());
    }

    static String arrayTypes() {
        Object made = new Impl[1];
        Impl[] back = (Impl[]) made;
        back[0] = new Impl();
        Object[] wide = back;
        String stored = "stored";
        try {
            wide[0] = "text";
        } catch (ArrayStoreException e) {
            stored = "refused";
        }
        return (made instanceof Impl[]) + " " + (made instanceof Base[]) + " " + (made instanceof String[]) + " "
            + (made instanceof Cloneable) + " " + stored + " " + Object.class.isAssignableFrom(Impl.class);
    }

    static String reflection() throws Exception {
        Class named = Class.forName("exec.Linkage$Named");
        Object made = Class.forName("exec.Linkage$Quiet").newInstance();
        return named.getDeclaredField("NAME").get(null) + " " + named.getDeclaredField("NUMBER").getInt(null) + " "
            + Impl.class.getDeclaredField("TEXT").get(null) + " " + made + " "
            + Impl.class.getDeclaredField("OWN").getInt(null) + " "
            + Impl.class.getDeclaredField("own").getInt(new Impl());
    }

    public static void main(String[] args) throws Exception {
        System.out.println(clones());
        System.out.println(monitors());
        System.out.println(objectMethods());
        System.out.println(arraysInNatives());
        System.out.println(identities());
        System.out.println(arrayTypes());
        System.out.println(reflection());
    }
}
