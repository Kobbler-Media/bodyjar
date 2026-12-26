package java.util;

/** The Arrays.binarySearch overloads; the class delegates to these. */
final class ArraySearch {
    private ArraySearch() {}

    static int binarySearch(byte[] a, byte key) {
        return search(a, 0, a.length, key);
    }

    static int binarySearch(byte[] a, int from, int to, byte key) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key);
    }

    private static int search(byte[] a, int low, int to, byte key) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            if (a[mid] < key) {
                low = mid + 1;
            } else if (a[mid] > key) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static int binarySearch(char[] a, char key) {
        return search(a, 0, a.length, key);
    }

    static int binarySearch(char[] a, int from, int to, char key) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key);
    }

    private static int search(char[] a, int low, int to, char key) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            if (a[mid] < key) {
                low = mid + 1;
            } else if (a[mid] > key) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static int binarySearch(short[] a, short key) {
        return search(a, 0, a.length, key);
    }

    static int binarySearch(short[] a, int from, int to, short key) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key);
    }

    private static int search(short[] a, int low, int to, short key) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            if (a[mid] < key) {
                low = mid + 1;
            } else if (a[mid] > key) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static int binarySearch(int[] a, int key) {
        return search(a, 0, a.length, key);
    }

    static int binarySearch(int[] a, int from, int to, int key) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key);
    }

    private static int search(int[] a, int low, int to, int key) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            if (a[mid] < key) {
                low = mid + 1;
            } else if (a[mid] > key) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static int binarySearch(long[] a, long key) {
        return search(a, 0, a.length, key);
    }

    static int binarySearch(long[] a, int from, int to, long key) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key);
    }

    private static int search(long[] a, int low, int to, long key) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            if (a[mid] < key) {
                low = mid + 1;
            } else if (a[mid] > key) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static int binarySearch(float[] a, float key) {
        return search(a, 0, a.length, key);
    }

    static int binarySearch(float[] a, int from, int to, float key) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key);
    }

    private static int search(float[] a, int low, int to, float key) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            int c = Float.compare(a[mid], key);
            if (c < 0) {
                low = mid + 1;
            } else if (c > 0) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static int binarySearch(double[] a, double key) {
        return search(a, 0, a.length, key);
    }

    static int binarySearch(double[] a, int from, int to, double key) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key);
    }

    private static int search(double[] a, int low, int to, double key) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            int c = Double.compare(a[mid], key);
            if (c < 0) {
                low = mid + 1;
            } else if (c > 0) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }

    static int binarySearch(Object[] a, Object key) {
        return search(a, 0, a.length, key, null);
    }

    static int binarySearch(Object[] a, Object key, Comparator c) {
        return search(a, 0, a.length, key, c);
    }

    static int binarySearch(Object[] a, int from, int to, Object key) {
        return binarySearch(a, from, to, key, null);
    }

    static int binarySearch(Object[] a, int from, int to, Object key, Comparator c) {
        ArraysExt.checkRange(a.length, from, to);
        return search(a, from, to, key, c);
    }

    private static int search(Object[] a, int low, int to, Object key, Comparator order) {
        int high = to - 1;
        while (low <= high) {
            int mid = low + high >>> 1;
            int c = order == null ? ((Comparable) a[mid]).compareTo(key) : order.compare(a[mid], key);
            if (c < 0) {
                low = mid + 1;
            } else if (c > 0) {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        return -(low + 1);
    }
}
