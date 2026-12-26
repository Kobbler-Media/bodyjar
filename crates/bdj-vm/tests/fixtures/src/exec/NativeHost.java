package exec;

/** Methods implemented by Rust natives. NativeStub.java has the same behaviour in Java. */
public class NativeHost {
    public static native int addII(int a, int b);
    public static native float addFF(float a, float b);
    public static native int bitsToFloat(int bits);
    public static native long roundtripLongs(long a, long b);

    public static int callAdd(int a, int b) {
        return addII(a, b) + addII(b, a);
    }
}