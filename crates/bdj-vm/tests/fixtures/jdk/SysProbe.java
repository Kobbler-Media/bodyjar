// Prints the JDK's System behaviour: arraycopy, identityHashCode, properties and time.
public class SysProbe {
    static void row(String label, Object v) {
        System.out.println("jdk/sys#" + label + " = " + v);
    }
    static void fault(String label, Runnable r) {
        try {
            r.run();
            System.out.println("jdk/sys#" + label + " = <no fault>");
        } catch (Throwable t) {
            System.out.println("jdk/sys#" + label + " = "
                + t.getClass().getSimpleName() + ": " + t.getMessage());
        }
    }
    static String ia(int[] a) {
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < a.length; i++) {
            if (i > 0) sb.append(',');
            sb.append(a[i]);
        }
        return sb.append(']').toString();
    }
    static String ea(Object[] a) {
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < a.length; i++) {
            if (i > 0) sb.append(',');
            sb.append(a[i]);
        }
        return sb.append(']').toString();
    }

    public static void main(String[] args) {
        int[] src = { 1, 2, 3, 4, 5 };
        int[] dst = new int[5];
        System.arraycopy(src, 0, dst, 1, 3);
        row("basic", ia(dst));
        int[] ov = { 1, 2, 3, 4, 5 };
        System.arraycopy(ov, 0, ov, 2, 3);
        row("overlapFwd", ia(ov));
        int[] ov2 = { 1, 2, 3, 4, 5 };
        System.arraycopy(ov2, 2, ov2, 0, 3);
        row("overlapBack", ia(ov2));
        int[] same = { 1, 2, 3 };
        System.arraycopy(same, 0, same, 0, 0);
        row("zeroLen", ia(same));
        System.arraycopy(src, 5, dst, 5, 0);
        row("zeroLenEdge", "<ok>");
        int[] self = { 1, 2, 3 };
        System.arraycopy(self, 0, self, 0, 3);
        row("selfCopy", ia(self));
        long[] ld = new long[3];
        int[] pi = { 1, 2, 3 };
        fault("primTypeMismatch", () -> System.arraycopy(pi, 0, ld, 0, 3));

        fault("srcShort", () -> System.arraycopy(new int[2], 0, new int[5], 0, 3));
        fault("dstShort", () -> System.arraycopy(new int[5], 0, new int[2], 0, 3));
        fault("negSrcPos", () -> System.arraycopy(new int[5], -1, new int[5], 0, 1));
        fault("negDstPos", () -> System.arraycopy(new int[5], 0, new int[5], -1, 1));
        fault("negLen", () -> System.arraycopy(new int[5], 0, new int[5], 0, -1));
        fault("srcPosOverflow", () -> System.arraycopy(new int[5], Integer.MAX_VALUE - 2, new int[5], 0, 5));
        fault("dstPosOverflow", () -> System.arraycopy(new int[5], 0, new int[5], Integer.MAX_VALUE - 2, 5));
        fault("lenOverflow", () -> System.arraycopy(new int[5], 0, new int[5], 0, Integer.MAX_VALUE - 2 + 3));
        fault("nullSrc", () -> System.arraycopy(null, 0, new int[5], 0, 1));
        fault("nullDst", () -> System.arraycopy(new int[5], 0, null, 0, 1));
        fault("nullSrcZero", () -> System.arraycopy(null, 0, new int[5], 0, 0));
        fault("nullDstZero", () -> System.arraycopy(new int[5], 0, null, 0, 0));
        fault("nullBoth", () -> System.arraycopy(null, 0, null, 0, 0));

        Object[] os = { "a", "b" };
        Object[] od = new Object[2];
        System.arraycopy(os, 0, od, 0, 2);
        row("objCopy", ea(od));
        Object[] nulls = new Object[2];
        System.arraycopy(nulls, 0, od, 0, 2);
        row("nullElemCopy", ea(od));
        fault("objStoreMismatch", () -> {
            Object[] s = { Integer.valueOf(1) };
            Object[] d = new String[1];
            System.arraycopy(s, 0, d, 0, 1);
        });
        fault("objStoreMismatchNullDestElem", () -> {
            Object[] s = { null };
            Object[] d = new String[1];
            System.arraycopy(s, 0, d, 0, 1);
        });

        Object o = new Object();
        row("identityStable", System.identityHashCode(o) == System.identityHashCode(o));
        row("identityNull", System.identityHashCode(null));
        Object a = new Object();
        Object b = new Object();
        row("identityDistinct", System.identityHashCode(a) != System.identityHashCode(b));
        row("identityUnchanged", System.identityHashCode(a) == System.identityHashCode(a));
        int[] arr = new int[1];
        row("identityArray", System.identityHashCode(arr) != 0);

        row("lineSeparator", System.lineSeparator().equals("\n"));
        row("lineSeparatorMethod", System.getProperty("line.separator").equals("\n"));
        row("fileSeparator", System.getProperty("file.separator").equals("/"));
        row("pathSeparator", System.getProperty("path.separator").equals(":"));
        row("unsetProperty", System.getProperty("no.such.prop") == null);
        System.setProperty("bodyjar.probe", "42");
        row("setProperty", "42".equals(System.getProperty("bodyjar.probe")));
        System.setProperty("bodyjar.probe", "43");
        row("overrideProperty", "43".equals(System.getProperty("bodyjar.probe")));
        row("javaVersionShape", System.getProperty("java.version") != null);

        long t0 = System.currentTimeMillis();
        long n0 = System.nanoTime();
        long spin = 0;
        for (int i = 0; i < 1_000_000; i++) spin += i;
        long t1 = System.currentTimeMillis();
        long n1 = System.nanoTime();
        row("currentTimeMonotonic", t1 >= t0);
        row("nanoTimeMonotonic", n1 > n0);
        row("currentTimePlausible", t1 > 1_600_000_000_000L);
        row("nanoSpan", (n1 - n0) >= 0);

        fault("negSrcNegLen", () -> System.arraycopy(new int[5], -1, new int[5], 0, -1));
        fault("negBothPos", () -> System.arraycopy(new int[5], -1, new int[5], -1, 1));
        fault("nullSrcNegLen", () -> System.arraycopy(null, -1, new int[5], 0, -1));
        fault("nullSrcPosBad", () -> System.arraycopy(null, -1, new int[5], 0, 1));
        fault("typeMismatchShort", () -> System.arraycopy(new int[2], 0, new long[5], 0, 3));
        fault("typeMismatchNegLen", () -> System.arraycopy(new int[5], 0, new long[5], 0, -1));
        fault("strAsSrc", () -> System.arraycopy("ab", 0, new Object[2], 0, 1));
        fault("strAsDst", () -> System.arraycopy(new Object[2], 0, "ab", 0, 1));
        fault("primToRef", () -> System.arraycopy(new int[2], 0, new Object[2], 0, 2));
        fault("refToPrim", () -> System.arraycopy(new Object[2], 0, new int[2], 0, 2));
        String[] d2 = new String[2];
        try {
            System.arraycopy(new Object[] { "a", Integer.valueOf(1) }, 0, d2, 0, 2);
        } catch (Throwable t) {
        }
        row("asePartial", ea(d2));
        fault("elemMismatchIface", () -> {
            Object[] s = { Integer.valueOf(1) };
            Comparable[] d = new Comparable[1];
            System.arraycopy(s, 0, d, 0, 1);
        });
        fault("srcPosPastEndZero", () -> System.arraycopy(new int[5], 7, new int[5], 7, 0));
        fault("dstPosPastEndZero", () -> System.arraycopy(new int[5], 0, new int[5], 7, 0));
        int[] bs = { 1, 2, 3 };
        int[] bd = new int[3];
        System.arraycopy(bs, 1, bd, 0, 2);
        row("boundaryFit", ia(bd));
        char[] cs = { 'a', 'b' };
        char[] cd = new char[2];
        System.arraycopy(cs, 0, cd, 0, 2);
        StringBuilder csb = new StringBuilder("[");
        for (int i = 0; i < cd.length; i++) {
            if (i > 0) csb.append(',');
            csb.append((int) cd[i]);
        }
        row("charCopy", csb.append(']').toString());
        byte[] bys = { 1, 2 };
        byte[] byd = new byte[2];
        System.arraycopy(bys, 0, byd, 0, 2);
        row("byteCopy", byd[0] + "/" + byd[1]);
        row("osNameShape", System.getProperty("os.name") != null);
        row("javaHomeShape", System.getProperty("java.home") != null);
        row("tmpdirShape", System.getProperty("java.io.tmpdir") != null);
        row("getenvShape", System.getenv("PATH") != null);
        // System.exit is not tried: it would end this program.
    }
}