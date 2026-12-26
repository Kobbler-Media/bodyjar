package exec;

/** boom is a Rust native that throws; Try.mirrorNativeThrow gives the expected value. */
public class TryNative {
    public static native void boom();

    public static int nativeThrow() {
        try {
            boom();
            return 0;
        } catch (ArithmeticException e) {
            return 1;
        }
    }
}