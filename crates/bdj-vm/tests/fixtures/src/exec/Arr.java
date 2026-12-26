package exec;

/** Multidimensional primitive arrays: allocation, instanceof and casts. */
public class Arr {

    public static int mna() {
        int[][] ii = new int[2][2];
        ii[0][1] = 3;
        return ii.length + ii[0].length * 100 + ii[0][1] * 1000;
    }

    public static int instanceofMatrix() {
        int r = 0;
        Object v;
        v = new int[2][2];
        r += (v instanceof Object[]) ? 1 : 0;
        r += (v instanceof Object[][]) ? 2 : 0;
        r += (v instanceof int[][]) ? 4 : 0;
        r += (v instanceof int[]) ? 8 : 0;
        v = new int[2];
        r += (v instanceof Object[]) ? 16 : 0;
        r += (v instanceof Object) ? 32 : 0;
        v = new Object[2];
        r += (v instanceof Object[]) ? 64 : 0;
        v = new Object[2][2];
        r += (v instanceof Object[][]) ? 128 : 0;
        r += (null instanceof Object[]) ? 256 : 0;
        return r;
    }

    public static int castOk() {
        Object[] a = (Object[]) (Object) new int[2][2];
        Object[] c = (Object[]) (Object) new Object[2][2];
        return a.length * 10 + c.length * 1000;
    }

    public static int faultCastPrimDimToRefDim() {
        Object[][] b = (Object[][]) (Object) new int[2][2];
        return b.length;
    }

    public static int faultCastRefDimToPrimDim() {
        int[][] b = (int[][]) (Object) new Object[2][2];
        return b.length;
    }

    public static int faultCastPrimToArray() {
        Object[] a = (Object[]) (Object) new int[2];
        return a.length;
    }
}