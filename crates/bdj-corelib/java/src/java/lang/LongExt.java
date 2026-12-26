package java.lang;

final class LongExt {
    private LongExt() {}

    static Long decode(String text) {
        return NumberExt.decodeLong(text);
    }

    static Long getLong(String name) {
        return getLong(name, null);
    }

    static Long getLong(String name, long otherwise) {
        Long value = getLong(name, null);
        return value == null ? Long.valueOf(otherwise) : value;
    }

    static Long getLong(String name, Long otherwise) {
        String text = NumberExt.property(name);
        try {
            return text == null ? otherwise : decode(text);
        } catch (NumberFormatException e) {
            return otherwise;
        }
    }

    static int bitCount(long n) {
        return Integer.bitCount((int) n) + Integer.bitCount((int) (n >>> 32));
    }

    static long highestOneBit(long n) {
        return n & Long.MIN_VALUE >>> numberOfLeadingZeros(n);
    }

    static long lowestOneBit(long n) {
        return n & -n;
    }

    static int numberOfLeadingZeros(long n) {
        int high = (int) (n >>> 32);
        return high != 0 ? Integer.numberOfLeadingZeros(high) : 32 + Integer.numberOfLeadingZeros((int) n);
    }

    static int numberOfTrailingZeros(long n) {
        int low = (int) n;
        return low != 0 ? Integer.numberOfTrailingZeros(low) : 32 + Integer.numberOfTrailingZeros((int) (n >>> 32));
    }

    static long reverse(long n) {
        return (long) Integer.reverse((int) n) << 32 | Integer.reverse((int) (n >>> 32)) & 0xffffffffL;
    }

    static long reverseBytes(long n) {
        return (long) Integer.reverseBytes((int) n) << 32 | Integer.reverseBytes((int) (n >>> 32)) & 0xffffffffL;
    }

    static long rotateLeft(long n, int by) {
        return n << by | n >>> -by;
    }

    static long rotateRight(long n, int by) {
        return n >>> by | n << -by;
    }

    static int signum(long n) {
        return (int) (n >> 63 | -n >>> 63);
    }
}
