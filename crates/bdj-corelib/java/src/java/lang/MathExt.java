package java.lang;

/** The Math and StrictMath members written over the numbers' bits. */
final class MathExt {
    private static final long SIGN = Long.MIN_VALUE;
    private static final int SIGN_F = Integer.MIN_VALUE;

    private MathExt() {}

    static double toDegrees(double radians) {
        return radians * 57.29577951308232;
    }

    static double toRadians(double degrees) {
        return degrees * 0.017453292519943295;
    }

    static double copySign(double size, double sign) {
        return Double.longBitsToDouble(
                Double.doubleToRawLongBits(size) & ~SIGN | Double.doubleToRawLongBits(sign) & SIGN);
    }

    static float copySign(float size, float sign) {
        return Float.intBitsToFloat(Float.floatToRawIntBits(size) & ~SIGN_F | Float.floatToRawIntBits(sign) & SIGN_F);
    }

    static int getExponent(double d) {
        return (int) (Double.doubleToRawLongBits(d) >> 52 & 0x7ff) - 1023;
    }

    static int getExponent(float f) {
        return (Float.floatToRawIntBits(f) >> 23 & 0xff) - 127;
    }

    static double nextUp(double d) {
        return nextAfter(d, Double.POSITIVE_INFINITY);
    }

    static float nextUp(float f) {
        return nextAfter(f, Double.POSITIVE_INFINITY);
    }

    static double nextAfter(double from, double to) {
        if (from == to || from != from || to != to) {
            return from == to ? to : from + to;
        }
        if (from == 0) {
            return copySign(Double.MIN_VALUE, to);
        }
        long bits = Double.doubleToRawLongBits(from);
        return Double.longBitsToDouble(from < to == from > 0 ? bits + 1 : bits - 1);
    }

    static float nextAfter(float from, double to) {
        if (from == to || from != from || to != to) {
            return from == to ? (float) to : from + (float) to;
        }
        if (from == 0) {
            return copySign(Float.MIN_VALUE, to < 0 ? -1f : 1f);
        }
        int bits = Float.floatToRawIntBits(from);
        return Float.intBitsToFloat(from < to == from > 0 ? bits + 1 : bits - 1);
    }

    static double ulp(double d) {
        double size = Math.abs(d);
        return Double.isInfinite(size) ? size : size == Double.MAX_VALUE ? 1.9958403095347198e292 : nextUp(size) - size;
    }

    static float ulp(float f) {
        float size = Math.abs(f);
        return Float.isInfinite(size) ? size : size == Float.MAX_VALUE ? 2.028241e31f : nextUp(size) - size;
    }
}
