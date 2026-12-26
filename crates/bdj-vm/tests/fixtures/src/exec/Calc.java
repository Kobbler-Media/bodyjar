package exec;

/** Arithmetic and conversions on edge values. */
public class Calc {

    public static int mulAdd(int a, int b, int c) {
        return (a + b) * c;
    }

    public static int divRem(int a, int b) {
        int q = a / b;
        int r = a % b;
        return q * 31 + r;
    }

    public static long divRemLong(long a, long b) {
        long q = a / b;
        long r = a % b;
        return q * 31 + r;
    }

    public static float floatEdges(float x, float y) {
        float s = x * y + (x - y);
        return s;
    }

    public static int floatBits(float x, float y) {
        float s = x * y + (x - y);
        return java.lang.Float.floatToRawIntBits(s);
    }

    public static long doubleBits(double x, double y) {
        double s = x * y + (x - y);
        return java.lang.Double.doubleToRawLongBits(s);
    }

    public static int cmpEdges(int a, int b) {
        int r = 0;
        if (a < b) r |= 1;
        if (a == b) r |= 2;
        if (a > b) r |= 4;
        if (a <= b) r |= 8;
        if (a >= b) r |= 16;
        if (a != b) r |= 32;
        r += Integer.compare(a, b);
        r += Long.compare(a, b);
        r += Integer.signum(a) * 3;
        r += Integer.numberOfLeadingZeros(a) + Integer.numberOfTrailingZeros(a);
        r += Integer.reverse(a) * 7 + Integer.rotateLeft(a, 3) * 11;
        return r;
    }

    public static int conversions(int i, long l, float f, double d) {
        int r = i;
        r ^= (int) l;
        r ^= (int) f;
        r ^= (int) d;
        r ^= (int) (byte) i;
        r ^= (char) i;
        r ^= (short) i;
        r ^= (int) (l << 33);
        r ^= java.lang.Double.doubleToRawLongBits(d) == 0 ? 0 : 1;
        r = r * 31 + (int) (float) d;
        return r;
    }

    public static int cvtSat(float f, double d) {
        int r = 0;
        r += (int) f;
        r += (int) d;
        r += (int) (f * 1e30f);
        r += (int) (d / 1e30);
        r += (int) ((float) d);
        return r;
    }

    public static int shifts(int a, int n) {
        int r = a << n;
        r ^= a >> n;
        r ^= a >>> n;
        long l = 0x123456789abcdefL;
        r ^= (int) (l << n);
        r ^= (int) (l >> n);
        r ^= (int) (l >>> n);
        r ^= (int) (l * 31);
        return r;
    }
}