package java.math;

import java.util.Random;

/** The value is held as {@link #toByteArray} returns it; the arithmetic is native. */
public class BigInteger extends Number implements Comparable {
    private static final int ADD = 0;
    private static final int SUBTRACT = 1;
    private static final int MULTIPLY = 2;
    private static final int DIVIDE = 3;
    private static final int REMAINDER = 4;
    private static final int GCD = 5;
    private static final int AND = 6;
    private static final int OR = 7;
    private static final int XOR = 8;

    private static final int DEFAULT_CERTAINTY = 100;

    public static final BigInteger ZERO = valueOf(0);
    public static final BigInteger ONE = valueOf(1);
    public static final BigInteger TEN = valueOf(10);

    private final byte[] bits;

    /** The mark keeps this apart from the public constructor, which copies and checks. */
    private BigInteger(byte[] minimal, Void mark) {
        bits = minimal;
    }

    public BigInteger(byte[] val) {
        if (val.length == 0) {
            throw new NumberFormatException("Zero length BigInteger");
        }
        bits = minimal(val);
    }

    public BigInteger(int signum, byte[] magnitude) {
        if (signum < -1 || signum > 1) {
            throw new NumberFormatException("Invalid signum value");
        }
        byte[] positive = new byte[magnitude.length + 1];
        System.arraycopy(magnitude, 0, positive, 1, magnitude.length);
        byte[] value = minimal(positive);
        if (signum == 0 && (value.length > 1 || value[0] != 0)) {
            throw new NumberFormatException("signum-magnitude mismatch");
        }
        bits = signum < 0 ? binary(SUBTRACT, ZERO.bits, value) : value;
    }

    public BigInteger(String val) {
        this(val, 10);
    }

    public BigInteger(String val, int radix) {
        if (radix < Character.MIN_RADIX || radix > Character.MAX_RADIX) {
            throw new NumberFormatException("Radix out of range");
        }
        if (val.length() == 0) {
            throw new NumberFormatException("Zero length BigInteger");
        }
        boolean plus = val.charAt(0) == '+' && !val.startsWith("+-");
        bits = parse(plus ? val.substring(1) : val, radix);
        if (bits == null) {
            throw new NumberFormatException("For input string: \"" + val + "\"");
        }
    }

    public BigInteger(int numBits, Random random) {
        this(1, randomBits(numBits, random));
    }

    public BigInteger(int bitLength, int certainty, Random random) {
        bits = prime(bitLength, certainty, random).bits;
    }

    private static native byte[] binary(int operation, byte[] a, byte[] b);

    private static native byte[] power(byte[] base, int exponent);

    /** Left for a positive distance, right for a negative one. */
    private static native byte[] shift(byte[] value, int distance);

    private static native byte[] modPower(byte[] base, byte[] exponent, byte[] modulus);

    private static native byte[] inverse(byte[] value, byte[] modulus);

    private static native int compare(byte[] a, byte[] b);

    private static native byte[] minimal(byte[] value);

    private static native byte[] ofLong(long value);

    /** Null if {@code digits} is not a number. */
    private static native byte[] parse(String digits, int radix);

    private static native String text(byte[] value, int radix);

    private static native double real(byte[] value);

    private static native float single(byte[] value);

    private static native boolean prime(byte[] value, int certainty);

    private BigInteger with(int operation, BigInteger other) {
        return new BigInteger(binary(operation, bits, other.bits), null);
    }

    private static byte[] randomBits(int count, Random random) {
        if (count < 0) {
            throw new IllegalArgumentException("numBits must be non-negative");
        }
        byte[] out = new byte[(int) (((long) count + 7) / 8)];
        if (out.length > 0) {
            random.nextBytes(out);
            out[0] &= (1 << 8 - (8 * out.length - count)) - 1;
        }
        return out;
    }

    private static BigInteger prime(int length, int certainty, Random random) {
        if (length < 2) {
            throw new ArithmeticException("bitLength < 2");
        }
        BigInteger top = ONE.shiftLeft(length - 1);
        while (true) {
            BigInteger candidate = new BigInteger(length - 1, random).or(top);
            if (length > 2) {
                candidate = candidate.or(ONE);
            }
            if (candidate.isProbablePrime(certainty)) {
                return candidate;
            }
        }
    }

    public static BigInteger probablePrime(int bitLength, Random random) {
        return prime(bitLength, DEFAULT_CERTAINTY, random);
    }

    public BigInteger nextProbablePrime() {
        if (signum() < 0) {
            throw new ArithmeticException("start < 0: " + this);
        }
        BigInteger two = valueOf(2);
        if (compareTo(two) < 0) {
            return two;
        }
        BigInteger next = add(testBit(0) ? two : ONE);
        while (!next.isProbablePrime(DEFAULT_CERTAINTY)) {
            next = next.add(two);
        }
        return next;
    }

    public boolean isProbablePrime(int certainty) {
        return certainty <= 0 || prime(bits, certainty);
    }

    public static BigInteger valueOf(long val) {
        return new BigInteger(ofLong(val), null);
    }

    public BigInteger add(BigInteger val) {
        return with(ADD, val);
    }

    public BigInteger subtract(BigInteger val) {
        return with(SUBTRACT, val);
    }

    public BigInteger multiply(BigInteger val) {
        return with(MULTIPLY, val);
    }

    public BigInteger divide(BigInteger val) {
        return with(DIVIDE, val);
    }

    public BigInteger remainder(BigInteger val) {
        return with(REMAINDER, val);
    }

    public BigInteger[] divideAndRemainder(BigInteger val) {
        BigInteger quotient = divide(val);
        return new BigInteger[] {quotient, subtract(quotient.multiply(val))};
    }

    public BigInteger pow(int exponent) {
        if (exponent < 0) {
            throw new ArithmeticException("Negative exponent");
        }
        return new BigInteger(power(bits, exponent), null);
    }

    public BigInteger gcd(BigInteger val) {
        return with(GCD, val);
    }

    public BigInteger abs() {
        return signum() < 0 ? negate() : this;
    }

    public BigInteger negate() {
        return ZERO.subtract(this);
    }

    public int signum() {
        return bits[0] < 0 ? -1 : bits.length == 1 && bits[0] == 0 ? 0 : 1;
    }

    private static void checkModulus(BigInteger m) {
        if (m.signum() <= 0) {
            throw new ArithmeticException("BigInteger: modulus not positive");
        }
    }

    public BigInteger mod(BigInteger m) {
        checkModulus(m);
        BigInteger rest = remainder(m);
        return rest.signum() < 0 ? rest.add(m) : rest;
    }

    public BigInteger modPow(BigInteger exponent, BigInteger m) {
        checkModulus(m);
        BigInteger base = exponent.signum() < 0 ? modInverse(m) : this;
        return new BigInteger(modPower(base.bits, exponent.abs().bits, m.bits), null);
    }

    public BigInteger modInverse(BigInteger m) {
        checkModulus(m);
        return m.equals(ONE) ? ZERO : new BigInteger(inverse(bits, m.bits), null);
    }

    public BigInteger shiftLeft(int n) {
        return new BigInteger(shift(bits, n), null);
    }

    public BigInteger shiftRight(int n) {
        // The distance -2^31 has no opposite, and nothing but zero can go that far.
        return n == Integer.MIN_VALUE ? shiftLeft(Integer.MAX_VALUE) : shiftLeft(-n);
    }

    public BigInteger and(BigInteger val) {
        return with(AND, val);
    }

    public BigInteger or(BigInteger val) {
        return with(OR, val);
    }

    public BigInteger xor(BigInteger val) {
        return with(XOR, val);
    }

    public BigInteger not() {
        return valueOf(-1).subtract(this);
    }

    public BigInteger andNot(BigInteger val) {
        return and(val.not());
    }

    /** Byte {@code i} from the low end, sign-extended without limit. */
    private int low(int i) {
        return i < bits.length ? bits[bits.length - 1 - i] : bits[0] >> 7;
    }

    public boolean testBit(int n) {
        if (n < 0) {
            throw new ArithmeticException("Negative bit address");
        }
        return (low(n >> 3) & 1 << (n & 7)) != 0;
    }

    private static BigInteger bit(int n) {
        if (n < 0) {
            throw new ArithmeticException("Negative bit address");
        }
        return ONE.shiftLeft(n);
    }

    public BigInteger setBit(int n) {
        return or(bit(n));
    }

    public BigInteger clearBit(int n) {
        return andNot(bit(n));
    }

    public BigInteger flipBit(int n) {
        return xor(bit(n));
    }

    public int getLowestSetBit() {
        for (int i = 0; i < bits.length; i++) {
            int b = low(i);
            if (b != 0) {
                int n = 8 * i;
                while ((b & 1) == 0) {
                    b >>= 1;
                    n++;
                }
                return n;
            }
        }
        return -1;
    }

    public int bitLength() {
        int top = bits[0] < 0 ? ~bits[0] : bits[0];
        int n = 8 * (bits.length - 1);
        for (; top != 0; top >>= 1) {
            n++;
        }
        return n;
    }

    public int bitCount() {
        int sign = bits[0] >> 7;
        int n = 0;
        for (int i = 0; i < bits.length; i++) {
            for (int b = (bits[i] ^ sign) & 255; b != 0; b &= b - 1) {
                n++;
            }
        }
        return n;
    }

    public int compareTo(BigInteger val) {
        return compare(bits, val.bits);
    }

    public int compareTo(Object o) {
        return compareTo((BigInteger) o);
    }

    public boolean equals(Object x) {
        return x == this || x instanceof BigInteger && compareTo((BigInteger) x) == 0;
    }

    public BigInteger min(BigInteger val) {
        return compareTo(val) < 0 ? this : val;
    }

    public BigInteger max(BigInteger val) {
        return compareTo(val) > 0 ? this : val;
    }

    public int hashCode() {
        byte[] magnitude = abs().bits;
        int hash = 0;
        int word = 0;
        for (int i = 0; i < magnitude.length; i++) {
            word = word << 8 | magnitude[i] & 255;
            if ((magnitude.length - 1 - i & 3) == 0) {
                hash = 31 * hash + word;
                word = 0;
            }
        }
        return hash * signum();
    }

    public String toString(int radix) {
        return text(bits, radix < Character.MIN_RADIX || radix > Character.MAX_RADIX ? 10 : radix);
    }

    public String toString() {
        return toString(10);
    }

    public byte[] toByteArray() {
        byte[] copy = new byte[bits.length];
        System.arraycopy(bits, 0, copy, 0, copy.length);
        return copy;
    }

    public int intValue() {
        return (int) longValue();
    }

    public long longValue() {
        long value = signum() < 0 ? -1 : 0;
        for (int i = Math.min(7, bits.length); i >= 0; i--) {
            value = value << 8 | low(i) & 255;
        }
        return value;
    }

    public float floatValue() {
        return single(bits);
    }

    public double doubleValue() {
        return real(bits);
    }
}
