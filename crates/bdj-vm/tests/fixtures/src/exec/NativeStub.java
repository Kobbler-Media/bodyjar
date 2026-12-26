package exec;

/** Java versions of the Rust natives; the two must behave the same. */
public class NativeStub {
    public static int addII(int a, int b) {
        return a + b;
    }

    public static float addFF(float a, float b) {
        return a + b;
    }

    public static int bitsToFloat(int bits) {
        return java.lang.Float.floatToRawIntBits(java.lang.Float.intBitsToFloat(bits));
    }

    public static long roundtripLongs(long a, long b) {
        return a * b - a;
    }
}