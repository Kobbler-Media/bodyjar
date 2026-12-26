package java.math;

/** {@code unscaled * 10^-scale}. */
public class BigDecimal extends Number implements Comparable {
    public static final int ROUND_UP = 0;
    public static final int ROUND_DOWN = 1;
    public static final int ROUND_CEILING = 2;
    public static final int ROUND_FLOOR = 3;
    public static final int ROUND_HALF_UP = 4;
    public static final int ROUND_HALF_DOWN = 5;
    public static final int ROUND_HALF_EVEN = 6;
    public static final int ROUND_UNNECESSARY = 7;

    public static final BigDecimal ZERO = valueOf(0);
    public static final BigDecimal ONE = valueOf(1);
    public static final BigDecimal TEN = valueOf(10);

    private static final BigInteger FIVE = BigInteger.valueOf(5);
    /** About as many digits as BigInteger holds. */
    private static final int MAX_ZEROS = 1 << 19;

    private final BigInteger unscaled;
    private final int scale;
    private int precision;

    public BigDecimal(BigInteger unscaledVal, int scale) {
        if (unscaledVal == null) {
            throw new NullPointerException();
        }
        unscaled = unscaledVal;
        this.scale = scale;
    }

    public BigDecimal(BigInteger val) {
        this(val, 0);
    }

    public BigDecimal(int val) {
        this((long) val);
    }

    public BigDecimal(long val) {
        this(BigInteger.valueOf(val), 0);
    }

    public BigDecimal(char[] in) {
        this(new String(in));
    }

    public BigDecimal(char[] in, int offset, int len) {
        this(text(in, offset, len));
    }

    private static String text(char[] in, int offset, int len) {
        if (offset < 0 || len < 0 || len > in.length - offset) {
            throw new NumberFormatException("Bad offset or len arguments for char[] input.");
        }
        return new String(in, offset, len);
    }

    public BigDecimal(String val) {
        int e = Math.max(val.indexOf('e'), val.indexOf('E'));
        String digits = e < 0 ? val : val.substring(0, e);
        long exponent = e < 0 ? 0 : exponent(val.substring(e + 1));
        int point = digits.indexOf('.');
        if (point >= 0) {
            exponent -= digits.length() - point - 1;
            digits = digits.substring(0, point) + digits.substring(point + 1);
            // What the point split must not turn into a sign: "1.-2" or ".-2".
            if (digits.lastIndexOf('-') > 0 || digits.lastIndexOf('+') > 0 || point == 0 && !startsWithDigit(digits)) {
                throw new NumberFormatException("For input string: \"" + val + "\"");
            }
        }
        if ((int) -exponent != -exponent) {
            throw new NumberFormatException("Scale out of range.");
        }
        unscaled = new BigInteger(digits);
        scale = (int) -exponent;
    }

    private static boolean startsWithDigit(String s) {
        return s.length() > 0 && Character.isDigit(s.charAt(0));
    }

    private static long exponent(String text) {
        String digits = text.startsWith("+") && !text.startsWith("+-") ? text.substring(1) : text;
        return Long.parseLong(digits);
    }

    /** The exact value of {@code val}. */
    public BigDecimal(double val) {
        if (Double.isNaN(val) || Double.isInfinite(val)) {
            throw new NumberFormatException("Infinite or NaN");
        }
        long bits = Double.doubleToLongBits(val);
        int exponent = (int) (bits >> 52 & 0x7ff);
        long fraction = bits & (1L << 52) - 1;
        long mantissa = exponent == 0 ? fraction << 1 : fraction | 1L << 52;
        exponent -= 1075;
        if (mantissa == 0) {
            unscaled = BigInteger.ZERO;
            scale = 0;
            return;
        }
        while ((mantissa & 1) == 0) {
            mantissa >>= 1;
            exponent++;
        }
        BigInteger odd = BigInteger.valueOf(bits < 0 ? -mantissa : mantissa);
        unscaled = exponent < 0 ? odd.multiply(FIVE.pow(-exponent)) : odd.shiftLeft(exponent);
        scale = Math.max(0, -exponent);
    }

    public static BigDecimal valueOf(long unscaledVal, int scale) {
        return new BigDecimal(BigInteger.valueOf(unscaledVal), scale);
    }

    public static BigDecimal valueOf(long val) {
        return valueOf(val, 0);
    }

    public static BigDecimal valueOf(double val) {
        return new BigDecimal(Double.toString(val));
    }

    private static int checkedScale(long scale) {
        if ((int) scale != scale) {
            throw new ArithmeticException(scale > 0 ? "Underflow" : "Overflow");
        }
        return (int) scale;
    }

    private static int saturatedScale(long scale) {
        return (int) Math.max(Integer.MIN_VALUE, Math.min(Integer.MAX_VALUE, scale));
    }

    private static BigInteger pow10(long n) {
        if (n > MAX_ZEROS) {
            throw new ArithmeticException("BigInteger would overflow supported range");
        }
        return BigInteger.TEN.pow((int) n);
    }

    /** The unscaled value this number has at a scale no smaller than its own. */
    private BigInteger at(long larger) {
        return larger == scale || signum() == 0 ? unscaled : unscaled.multiply(pow10(larger - scale));
    }

    private static BigInteger rounded(BigInteger a, BigInteger b, int mode) {
        if (mode < ROUND_UP || mode > ROUND_UNNECESSARY) {
            throw new IllegalArgumentException("Invalid rounding mode");
        }
        BigInteger[] parts = a.divideAndRemainder(b);
        if (parts[1].signum() == 0) {
            return parts[0];
        }
        int sign = a.signum() * b.signum();
        boolean away;
        switch (mode) {
            case ROUND_UNNECESSARY:
                throw new ArithmeticException("Rounding necessary");
            case ROUND_UP:
                away = true;
                break;
            case ROUND_DOWN:
                away = false;
                break;
            case ROUND_CEILING:
                away = sign > 0;
                break;
            case ROUND_FLOOR:
                away = sign < 0;
                break;
            default:
                int half = parts[1].abs().shiftLeft(1).compareTo(b.abs());
                away = half > 0 || half == 0
                        && (mode == ROUND_HALF_UP || mode == ROUND_HALF_EVEN && parts[0].testBit(0));
        }
        return away ? parts[0].add(BigInteger.valueOf(sign)) : parts[0];
    }

    public BigDecimal add(BigDecimal augend) {
        int larger = Math.max(scale, augend.scale);
        return new BigDecimal(at(larger).add(augend.at(larger)), larger);
    }

    public BigDecimal subtract(BigDecimal subtrahend) {
        return add(subtrahend.negate());
    }

    public BigDecimal multiply(BigDecimal multiplicand) {
        return new BigDecimal(unscaled.multiply(multiplicand.unscaled), checkedScale((long) scale + multiplicand.scale));
    }

    private static void checkDivisor(BigDecimal dividend, BigDecimal divisor) {
        if (divisor.signum() == 0) {
            throw new ArithmeticException(dividend.signum() == 0 ? "Division undefined" : "Division by zero");
        }
    }

    public BigDecimal divide(BigDecimal divisor, int scale, int roundingMode) {
        checkDivisor(this, divisor);
        long shift = (long) scale + divisor.scale - this.scale;
        BigInteger a = shift > 0 && signum() != 0 ? unscaled.multiply(pow10(shift)) : unscaled;
        BigInteger b = shift < 0 ? divisor.unscaled.multiply(pow10(-shift)) : divisor.unscaled;
        return new BigDecimal(rounded(a, b, roundingMode), scale);
    }

    public BigDecimal divide(BigDecimal divisor, int roundingMode) {
        return divide(divisor, scale, roundingMode);
    }

    public BigDecimal divide(BigDecimal divisor) {
        checkDivisor(this, divisor);
        long preferred = (long) scale - divisor.scale;
        if (signum() == 0) {
            return valueOf(0, saturatedScale(preferred));
        }
        BigInteger rest = divisor.unscaled.divide(unscaled.gcd(divisor.unscaled)).abs();
        int twos = rest.getLowestSetBit();
        rest = rest.shiftRight(twos);
        int fives = 0;
        while (!rest.equals(BigInteger.ONE)) {
            BigInteger[] parts = rest.divideAndRemainder(FIVE);
            if (parts[1].signum() != 0) {
                throw new ArithmeticException(
                        "Non-terminating decimal expansion; no exact representable decimal result.");
            }
            rest = parts[0];
            fives++;
        }
        int digits = Math.max(twos, fives);
        return new BigDecimal(unscaled.multiply(pow10(digits)).divide(divisor.unscaled),
                checkedScale(preferred + digits));
    }

    public BigDecimal divideToIntegralValue(BigDecimal divisor) {
        checkDivisor(this, divisor);
        int preferred = saturatedScale((long) scale - divisor.scale);
        if (signum() == 0 || compareMagnitude(divisor) < 0) {
            return valueOf(0, preferred);
        }
        long shift = (long) divisor.scale - scale;
        BigInteger a = shift > 0 ? unscaled.multiply(pow10(shift)) : unscaled;
        BigInteger b = shift < 0 ? divisor.unscaled.multiply(pow10(-shift)) : divisor.unscaled;
        BigDecimal quotient = new BigDecimal(a.divide(b));
        return preferred >= 0 ? quotient.setScale(preferred) : quotient.withoutZeros(preferred);
    }

    public BigDecimal remainder(BigDecimal divisor) {
        return divideAndRemainder(divisor)[1];
    }

    public BigDecimal[] divideAndRemainder(BigDecimal divisor) {
        BigDecimal quotient = divideToIntegralValue(divisor);
        return new BigDecimal[] {quotient, subtract(quotient.multiply(divisor))};
    }

    public BigDecimal pow(int n) {
        if (n < 0 || n > 999999999) {
            throw new ArithmeticException("Invalid operation");
        }
        return new BigDecimal(unscaled.pow(n), checkedScale((long) scale * n));
    }

    public BigDecimal abs() {
        return signum() < 0 ? negate() : this;
    }

    public BigDecimal negate() {
        return new BigDecimal(unscaled.negate(), scale);
    }

    public BigDecimal plus() {
        return this;
    }

    public int signum() {
        return unscaled.signum();
    }

    public int scale() {
        return scale;
    }

    public int precision() {
        if (precision == 0) {
            precision = unscaled.abs().toString().length();
        }
        return precision;
    }

    public BigInteger unscaledValue() {
        return unscaled;
    }

    public BigDecimal setScale(int newScale, int roundingMode) {
        if (roundingMode < ROUND_UP || roundingMode > ROUND_UNNECESSARY) {
            throw new IllegalArgumentException("Invalid rounding mode");
        }
        if (newScale == scale) {
            return this;
        }
        return newScale > scale ? new BigDecimal(at(newScale), newScale)
                : new BigDecimal(signum() == 0 ? unscaled
                        : rounded(unscaled, pow10((long) scale - newScale), roundingMode), newScale);
    }

    public BigDecimal setScale(int newScale) {
        return setScale(newScale, ROUND_UNNECESSARY);
    }

    public BigDecimal movePointLeft(int n) {
        return n == 0 ? this : moved((long) scale + n);
    }

    public BigDecimal movePointRight(int n) {
        return n == 0 ? this : moved((long) scale - n);
    }

    private BigDecimal moved(long newScale) {
        BigDecimal moved = new BigDecimal(unscaled, checkedScale(newScale));
        return moved.scale < 0 ? moved.setScale(0) : moved;
    }

    public BigDecimal scaleByPowerOfTen(int n) {
        return new BigDecimal(unscaled, checkedScale((long) scale - n));
    }

    public BigDecimal stripTrailingZeros() {
        return signum() == 0 ? ZERO : withoutZeros(Integer.MIN_VALUE);
    }

    private BigDecimal withoutZeros(int smallestScale) {
        BigInteger value = unscaled;
        int newScale = scale;
        while (newScale > smallestScale && !value.testBit(0)) {
            BigInteger[] parts = value.divideAndRemainder(BigInteger.TEN);
            if (parts[1].signum() != 0) {
                break;
            }
            value = parts[0];
            newScale--;
        }
        return newScale == scale ? this : new BigDecimal(value, newScale);
    }

    public BigDecimal ulp() {
        return valueOf(1, scale);
    }

    private int compareMagnitude(BigDecimal val) {
        if (signum() == 0 || val.signum() == 0) {
            return Math.abs(signum()) - Math.abs(val.signum());
        }
        long mine = (long) precision() - scale;
        long other = (long) val.precision() - val.scale;
        if (mine != other) {
            return mine < other ? -1 : 1;
        }
        int larger = Math.max(scale, val.scale);
        return at(larger).abs().compareTo(val.at(larger).abs());
    }

    public int compareTo(BigDecimal val) {
        int sign = signum();
        return sign == val.signum() ? sign * compareMagnitude(val) : sign < val.signum() ? -1 : 1;
    }

    public int compareTo(Object o) {
        return compareTo((BigDecimal) o);
    }

    public boolean equals(Object x) {
        return x instanceof BigDecimal && scale == ((BigDecimal) x).scale && unscaled.equals(((BigDecimal) x).unscaled);
    }

    public BigDecimal min(BigDecimal val) {
        return compareTo(val) <= 0 ? this : val;
    }

    public BigDecimal max(BigDecimal val) {
        return compareTo(val) >= 0 ? this : val;
    }

    public int hashCode() {
        return 31 * unscaled.hashCode() + scale;
    }

    public String toString() {
        return scientific(false);
    }

    public String toEngineeringString() {
        return scientific(true);
    }

    private String scientific(boolean engineering) {
        String digits = unscaled.abs().toString();
        long exponent = -(long) scale + digits.length() - 1;
        if (scale >= 0 && exponent >= -6) {
            return toPlainString();
        }
        int whole = 1;
        if (engineering) {
            int above = (int) (exponent % 3);
            above = above < 0 ? above + 3 : above;
            exponent -= above;
            whole += above;
            if (signum() == 0) {
                // A zero shows its exponent through its fraction digits: 0.00E+3.
                digits = above == 0 ? "0" : above == 1 ? "000" : "00";
                exponent += above == 0 ? 0 : 3;
                whole = 1;
            }
        }
        StringBuffer out = new StringBuffer(signum() < 0 ? "-" : "").append(digits);
        while (digits.length() < whole) {
            out.append('0');
            whole--;
        }
        if (digits.length() > whole) {
            out.insert(out.length() - digits.length() + whole, '.');
        }
        if (exponent != 0) {
            out.append(exponent > 0 ? "E+" : "E").append(exponent);
        }
        return out.toString();
    }

    public String toPlainString() {
        if (scale == 0 || signum() == 0 && scale < 0) {
            return unscaled.toString();
        }
        if (scale > MAX_ZEROS || scale < -MAX_ZEROS) {
            throw new OutOfMemoryError("BigDecimal has too many zeros to print");
        }
        if (scale < 0) {
            return at(0).toString();
        }
        String digits = unscaled.abs().toString();
        StringBuffer out = new StringBuffer(signum() < 0 ? "-" : "");
        for (int i = digits.length(); i <= scale; i++) {
            out.append('0');
        }
        out.append(digits);
        return out.insert(out.length() - scale, '.').toString();
    }

    public BigInteger toBigInteger() {
        return (long) precision() - scale <= 0 ? BigInteger.ZERO : setScale(0, ROUND_DOWN).unscaled;
    }

    public BigInteger toBigIntegerExact() {
        return setScale(0).unscaled;
    }

    public long longValue() {
        // 10^64 and up is a multiple of 2^64.
        return scale <= -64 ? 0 : toBigInteger().longValue();
    }

    public int intValue() {
        return (int) longValue();
    }

    private long exact(int bits) {
        if (signum() == 0) {
            return 0;
        }
        if ((long) precision() - scale > 19) {
            throw new ArithmeticException("Overflow");
        }
        if ((long) precision() - scale <= 0) {
            throw new ArithmeticException("Rounding necessary");
        }
        BigInteger whole = toBigIntegerExact();
        if (whole.bitLength() >= bits) {
            throw new ArithmeticException("Overflow");
        }
        return whole.longValue();
    }

    public long longValueExact() {
        return exact(64);
    }

    public int intValueExact() {
        return (int) exact(32);
    }

    public short shortValueExact() {
        return (short) exact(16);
    }

    public byte byteValueExact() {
        return (byte) exact(8);
    }

    public float floatValue() {
        return Float.parseFloat(toString());
    }

    public double doubleValue() {
        return Double.parseDouble(toString());
    }
}
