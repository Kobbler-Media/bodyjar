package java.util;

import java.lang.reflect.Array;

/** The Arrays members that treat an array as a value; the class delegates to these. */
final class ArrayContents {
    private ArrayContents() {}

    static int hashCode(boolean[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + (a[i] ? 1231 : 1237);
        }
        return h;
    }

    static int hashCode(byte[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + a[i];
        }
        return h;
    }

    static int hashCode(char[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + a[i];
        }
        return h;
    }

    static int hashCode(short[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + a[i];
        }
        return h;
    }

    static int hashCode(int[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + a[i];
        }
        return h;
    }

    static int hashCode(long[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + (int) (a[i] ^ a[i] >>> 32);
        }
        return h;
    }

    static int hashCode(float[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + Float.floatToIntBits(a[i]);
        }
        return h;
    }

    static int hashCode(double[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            long bits = Double.doubleToLongBits(a[i]);
            h = 31 * h + (int) (bits ^ bits >>> 32);
        }
        return h;
    }

    static int hashCode(Object[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + (a[i] == null ? 0 : a[i].hashCode());
        }
        return h;
    }

    static int deepHashCode(Object[] a) {
        if (a == null) {
            return 0;
        }
        int h = 1;
        for (int i = 0; i < a.length; i++) {
            h = 31 * h + deepHash(a[i]);
        }
        return h;
    }

    private static int deepHash(Object o) {
        if (o == null) {
            return 0;
        }
        if (o instanceof Object[]) {
            return deepHashCode((Object[]) o);
        }
        if (!o.getClass().isArray()) {
            return o.hashCode();
        }
        int h = 1;
        for (int i = 0; i < Array.getLength(o); i++) {
            h = 31 * h + Array.get(o, i).hashCode();
        }
        return h;
    }

    static boolean deepEquals(Object[] a, Object[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (!deepSame(a[i], b[i])) {
                return false;
            }
        }
        return true;
    }

    private static boolean deepSame(Object a, Object b) {
        if (a instanceof Object[] && b instanceof Object[]) {
            return deepEquals((Object[]) a, (Object[]) b);
        }
        if (a == null || b == null || !a.getClass().isArray() || a.getClass() != b.getClass()) {
            return KeyValue.same(a, b);
        }
        int n = Array.getLength(a);
        if (n != Array.getLength(b)) {
            return false;
        }
        for (int i = 0; i < n; i++) {
            if (!Array.get(a, i).equals(Array.get(b, i))) {
                return false;
            }
        }
        return true;
    }

    static String deepToString(Object[] a) {
        if (a == null) {
            return "null";
        }
        StringBuffer out = new StringBuffer();
        deepText(out, a, new ArrayList());
        return out.toString();
    }

    private static void deepText(StringBuffer out, Object[] a, List outer) {
        for (int i = 0; i < outer.size(); i++) {
            if (outer.get(i) == a) {
                out.append("[...]");
                return;
            }
        }
        outer.add(a);
        out.append('[');
        for (int i = 0; i < a.length; i++) {
            if (i > 0) {
                out.append(", ");
            }
            if (a[i] instanceof Object[]) {
                deepText(out, (Object[]) a[i], outer);
            } else if (a[i] == null || !a[i].getClass().isArray()) {
                out.append(a[i]);
            } else {
                Object[] boxed = new Object[Array.getLength(a[i])];
                for (int k = 0; k < boxed.length; k++) {
                    boxed[k] = Array.get(a[i], k);
                }
                out.append(Arrays.toString(boxed));
            }
        }
        out.append(']');
        outer.remove(outer.size() - 1);
    }

    static Object[] copyOf(Object[] a, int newLength) {
        return copyOf(a, newLength, a.getClass());
    }

    static Object[] copyOf(Object[] a, int newLength, Class type) {
        Object[] out = (Object[]) Array.newInstance(type.getComponentType(), newLength);
        System.arraycopy(a, 0, out, 0, Math.min(a.length, newLength));
        return out;
    }

    static Object[] copyOfRange(Object[] a, int from, int to) {
        return copyOfRange(a, from, to, a.getClass());
    }

    static Object[] copyOfRange(Object[] a, int from, int to, Class type) {
        if (from > to) {
            throw new IllegalArgumentException(from + " > " + to);
        }
        if (from < 0 || from > a.length) {
            throw new ArrayIndexOutOfBoundsException("Array index out of range: " + from);
        }
        Object[] out = (Object[]) Array.newInstance(type.getComponentType(), to - from);
        System.arraycopy(a, from, out, 0, Math.min(a.length, to) - from);
        return out;
    }
}
