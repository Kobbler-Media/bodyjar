package java.util;

import java.io.Serializable;

/** The Arrays members that need no native support; the class delegates to these. */
final class ArraysExt {
    private ArraysExt() {}

    static void checkRange(int length, int from, int to) {
        if (from > to) {
            throw new IllegalArgumentException("fromIndex(" + from + ") > toIndex(" + to + ")");
        }
        if (from < 0) {
            throw new ArrayIndexOutOfBoundsException("Array index out of range: " + from);
        }
        if (to > length) {
            throw new ArrayIndexOutOfBoundsException("Array index out of range: " + to);
        }
    }

    static boolean equals(boolean[] a, boolean[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    static boolean equals(byte[] a, byte[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    static boolean equals(char[] a, char[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    static boolean equals(short[] a, short[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    static boolean equals(int[] a, int[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    static boolean equals(long[] a, long[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    static boolean equals(float[] a, float[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (Float.floatToIntBits(a[i]) != Float.floatToIntBits(b[i])) {
                return false;
            }
        }
        return true;
    }

    static boolean equals(double[] a, double[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (Double.doubleToLongBits(a[i]) != Double.doubleToLongBits(b[i])) {
                return false;
            }
        }
        return true;
    }

    static void sort(byte[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        byte[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(char[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        char[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(short[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        short[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(int[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        int[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(long[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        long[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(float[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        float[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(double[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        double[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(Object[] a, int fromIndex, int toIndex) {
        checkRange(a.length, fromIndex, toIndex);
        Object[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static void sort(Object[] a, int fromIndex, int toIndex, Comparator c) {
        checkRange(a.length, fromIndex, toIndex);
        Object[] part = Arrays.copyOfRange(a, fromIndex, toIndex);
        Arrays.sort(part, c);
        System.arraycopy(part, 0, a, fromIndex, part.length);
    }

    static boolean equals(Object[] a, Object[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (!(a[i] == null ? b[i] == null : a[i].equals(b[i]))) {
                return false;
            }
        }
        return true;
    }

    static List asList(Object[] a) {
        return new ArrayView(a);
    }

    private static class ArrayView extends AbstractList implements RandomAccess, Serializable {
        private final Object[] a;

        ArrayView(Object[] a) {
            if (a == null) {
                throw new NullPointerException();
            }
            this.a = a;
        }

        public int size() {
            return a.length;
        }

        public Object get(int index) {
            return a[index];
        }

        public Object set(int index, Object element) {
            Object old = a[index];
            a[index] = element;
            return old;
        }
    }
}
