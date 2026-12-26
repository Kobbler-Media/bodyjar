package fix;

import java.util.Arrays;
import java.util.Collections;
import java.util.Random;
import java.util.TreeMap;

/** The order, the text and the parsing of double and float, at the edges of their ranges. */
public class Numbers {
    private static final double[] DOUBLES = {1.5, -1.0, 1.0, -2.5, 0.0, -0.0, Double.NaN, Double.NEGATIVE_INFINITY,
        Double.POSITIVE_INFINITY, Double.MIN_VALUE, -Double.MIN_VALUE, Double.MAX_VALUE, -Double.MAX_VALUE, -1.5,
        Double.longBitsToDouble(0xfff8000000000001L)};

    private static float narrow(double d) {
        return d == Double.MIN_VALUE ? Float.MIN_VALUE : d == -Double.MIN_VALUE ? -Float.MIN_VALUE
                : d == Double.MAX_VALUE ? Float.MAX_VALUE : d == -Double.MAX_VALUE ? -Float.MAX_VALUE : (float) d;
    }

    /** Every way to compare two boxes of the same type. */
    private static String compared(Comparable[] all) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            for (int k = 0; k < all.length; k++) {
                int c = all[i].compareTo(all[k]);
                out.append(c < 0 ? '<' : c > 0 ? '>' : '=').append(all[i].equals(all[k]) ? "e" : "");
            }
            out.append(' ');
        }
        Comparable[] sorted = (Comparable[]) all.clone();
        Arrays.sort(sorted);
        out.append(Arrays.asList(sorted));
        TreeMap map = new TreeMap();
        for (int i = 0; i < all.length; i++) {
            map.put(all[i], new Integer(i));
        }
        out.append(map).append(map.headMap(all[2])).append(map.tailMap(all[1]));
        for (int i = 0; i < all.length; i++) {
            int at = Arrays.binarySearch(sorted, all[i]);
            out.append(sorted[at].equals(all[i])).append(Collections.binarySearch((java.util.List) Arrays.asList(sorted), (Object) all[i]) == at);
        }
        java.util.List list = Arrays.asList((Object[]) all.clone());
        Collections.sort(list, Collections.reverseOrder());
        return out.append(list).append(Collections.max(list)).append(Collections.min(list)).toString();
    }

    static String doubleOrder() {
        Double[] boxes = new Double[DOUBLES.length];
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < boxes.length; i++) {
            boxes[i] = new Double(DOUBLES[i]);
            for (int k = 0; k < boxes.length; k++) {
                out.append(Double.compare(DOUBLES[i], DOUBLES[k])).append(new Double(DOUBLES[k]).compareTo(boxes[i]));
            }
        }
        double[] sorted = (double[]) DOUBLES.clone();
        Arrays.sort(sorted);
        for (int i = 0; i < sorted.length; i++) {
            out.append(sorted[i]).append(',').append(sorted[Arrays.binarySearch(sorted, DOUBLES[i])] == DOUBLES[i]);
        }
        out.append(Arrays.binarySearch(sorted, -1.25)).append(Arrays.binarySearch(sorted, 1.25));
        double[] part = (double[]) DOUBLES.clone();
        Arrays.sort(part, 3, 11);
        return out + Arrays.toString(part) + compared(boxes);
    }

    static String floatOrder() {
        Float[] boxes = new Float[DOUBLES.length];
        float[] sorted = new float[DOUBLES.length];
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < boxes.length; i++) {
            sorted[i] = narrow(DOUBLES[i]);
            boxes[i] = new Float(sorted[i]);
            for (int k = 0; k <= i; k++) {
                out.append(Float.compare(sorted[i], sorted[k])).append(boxes[k].compareTo(boxes[i]));
            }
        }
        Arrays.sort(sorted);
        for (int i = 0; i < sorted.length; i++) {
            out.append(sorted[i]).append(',').append(sorted[Arrays.binarySearch(sorted, narrow(DOUBLES[i]))] == narrow(DOUBLES[i]));
        }
        return out.append(Arrays.binarySearch(sorted, -1.25f)).append(Arrays.binarySearch(sorted, 1.25f)) + compared(boxes);
    }

    static String text() {
        long[] bits = {1, 2, 3, 4, 5, 10, 20, 21, 0xfffffffffffffL, 0x10000000000000L, 0x10000000000001L, 0x7fefffffffffffffL,
            0x44b52d02c7e14af6L, 0x44b52d02c7e14af7L, 0x3f50624dd2f1a9fcL, 0x416312d000000000L};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < bits.length; i++) {
            out.append(Double.longBitsToDouble(bits[i])).append(' ').append(-Double.longBitsToDouble(bits[i])).append(' ');
        }
        int[] small = {1, 2, 3, 4, 5, 6, 7, 10, 71, 0x7fffff, 0x800000, 0x7f7fffff, 0x4b800000, 0x4b189680};
        for (int i = 0; i < small.length; i++) {
            out.append(Float.intBitsToFloat(small[i])).append(' ');
        }
        // Powers of ten and of two, where the shortest text is short or the gap below is half the gap above.
        for (int e = -330; e < 310; e += 7) {
            out.append(Double.parseDouble("1e" + e)).append(' ').append(Math.pow(2, e * 3)).append(' ');
        }
        for (int e = -149; e < 128; e += 3) {
            out.append((float) Math.pow(2, e)).append(' ');
        }
        return out.toString();
    }

    private static String digest(int h, int i) {
        return i % 200 == 0 ? Integer.toHexString(h) + " " : "";
    }

    /** Text of random values and back, half of them subnormal. */
    static String randomText() {
        Random r = new Random(42);
        StringBuffer out = new StringBuffer();
        int h = 0;
        for (int i = 1; i <= 4000; i++) {
            long bits = r.nextLong();
            int small = r.nextInt();
            if (i % 2 == 0) {
                bits &= 0x800fffffffffffffL;
                bits >>= r.nextInt(50);
                small &= 0x807fffff;
            }
            double d = Double.longBitsToDouble(bits);
            float f = Float.intBitsToFloat(small);
            String text = d + " " + f;
            h = h * 31 + text.hashCode();
            h = h * 31 + (Double.doubleToLongBits(Double.parseDouble("" + d)) == Double.doubleToLongBits(d) ? 1 : 0);
            h = h * 31 + (Float.floatToIntBits(Float.parseFloat("" + f)) == Float.floatToIntBits(f) ? 1 : 0);
            h = h * 31 + Float.floatToIntBits((float) d);
            out.append(digest(h, i));
        }
        return out.toString();
    }

    private static String zeros(int n) {
        char[] all = new char[n];
        Arrays.fill(all, '0');
        return new String(all);
    }

    static String parsing() {
        String[] texts = {"1e400", "-1e400", "1e-400", "-1e-400", "4.9e-324", "2.4703282292062327e-324", "2.4703282292062328e-324",
            "2.47032822920623272088284396434110686182e-324", "7.4e-324", "2.2250738585072011e-308", "2.2250738585072012e-308",
            "2.2250738585072014E-308", "1.7976931348623157e308", "1.7976931348623158e308", "1.7976931348623159e308",
            "1e99999999999", "1e-99999999999", "0e99999999999", "1e2147483647", "1e2147483648", "1e-2147483649", "1e4294967296",
            "1e-4294967299", "1e99999999999999999999999", "0." + zeros(400) + "1e401", "1" + zeros(400) + "e-400",
            "0." + zeros(400) + "1e500", "9007199254740993", "9007199254740992.99999999999999999999999",
            "9007199254740993." + zeros(700) + "1", "0x1p-1074", "0x1p-1075", "0x1.0000001p-1075", "0x1p4294967299",
            "0x1p-4294967299", "0x1p-99999999999", "0x1p99999999999", "0x1.fffffffffffffp1023", "0x1.fffffffffffff8p1023",
            "0x1.fffffffffffff7ffffp1023", "0x123456789abcdef0123456789abcdef0123456789p-160",
            "0x1000000000000080000000000000000000000000000000001p0", "0x1000000000000080000000000000000000000000000000000p0",
            "0x0." + zeros(100) + "1p404", "0x1" + zeros(300) + "p-1200", "0x1.8p1", "0x.8p0", "0x1.0p-1022", "0x0.fffffffffffff8p-1022",
            "0x1.00000100000000000001p0", "0x1.000001p0", "0x1.000003p0", "0x1p-149", "0x1p-150", "0x1.000000000000001p-150",
            "1.4e-45", "7.0e-46", "7.1e-46", "3.4028235e38", "3.4028236e38", "1.17549435e-38", "1.00000005960464477539062500001",
            "1.000000059604644775390625", "0x0p999999999999", "0x1p", "0x.p1", "1e", "1e+", "0x1.8", "", " ", "1..2"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < texts.length; i++) {
            try {
                out.append(Long.toHexString(Double.doubleToLongBits(Double.parseDouble(texts[i])))).append('/')
                        .append(Integer.toHexString(Float.floatToIntBits(Float.parseFloat(texts[i])))).append(' ');
            } catch (NumberFormatException e) {
                out.append("bad ");
            }
        }
        return out.toString();
    }

    /** Random decimal and hexadecimal text, much of it far outside the range. */
    static String randomParsing() {
        Random r = new Random(7);
        StringBuffer out = new StringBuffer();
        int h = 0;
        for (int i = 1; i <= 4000; i++) {
            boolean hex = i % 2 == 0;
            StringBuffer s = new StringBuffer(hex ? "0x" : "");
            int digits = 1 + r.nextInt(i % 5 == 0 ? 60 : 20);
            int point = r.nextInt(digits + 1);
            for (int k = 0; k < digits; k++) {
                s.append(k == point ? "." : "").append(Character.forDigit(r.nextInt(hex ? 16 : 10), 16));
            }
            int[] ranges = {5, 60, 330, 1100};
            int range = ranges[r.nextInt(4)];
            s.append(hex ? 'p' : 'e').append(r.nextInt(2 * range) - range);
            long bits = Double.doubleToLongBits(Double.parseDouble(s.toString()));
            h = h * 31 + (int) (bits ^ bits >>> 32);
            h = h * 31 + Float.floatToIntBits(Float.parseFloat(s.toString()));
            out.append(digest(h, i));
        }
        return out.toString();
    }

    private static double anyDouble(Random r) {
        switch (r.nextInt(5)) {
            case 0: return Double.longBitsToDouble(r.nextLong());
            case 1: return Double.longBitsToDouble(r.nextLong() & 0x800fffffffffffffL);
            case 2: return (r.nextInt(80) - 40) / 2.0;
            case 3: return DOUBLES[r.nextInt(DOUBLES.length)];
            default: return r.nextInt(2000) * Math.pow(2, r.nextInt(120) - 60);
        }
    }

    /** The remainder and rounding, with many quotients halfway between two whole numbers. */
    static String remainders() {
        Random r = new Random(8);
        StringBuffer out = new StringBuffer();
        int h = 0;
        for (int i = 1; i <= 20000; i++) {
            double p = anyDouble(r);
            double x = r.nextInt(4) == 0 ? p * (r.nextInt(9) - 4) / 2 : anyDouble(r);
            long bits = Double.doubleToLongBits(Math.IEEEremainder(x, p));
            h = h * 31 + (int) (bits ^ bits >>> 32);
            h = h * 31 + Math.round((float) x) + (int) Math.round(p);
            if (i % 1000 == 0) {
                out.append(Integer.toHexString(h)).append(' ');
            }
        }
        return out.toString();
    }

    /** Whole numbers in every radix, around the ends of int and long. */
    static String wholeNumbers() {
        Random r = new Random(9);
        StringBuffer out = new StringBuffer();
        int h = 0;
        for (int i = 1; i <= 20000; i++) {
            int radix = 2 + r.nextInt(35);
            long v = r.nextBoolean() ? r.nextLong() >> r.nextInt(64) : r.nextBoolean() ? Long.MIN_VALUE : Integer.MAX_VALUE;
            String s = Long.toString(v + r.nextInt(5) - 2, radix);
            switch (r.nextInt(8)) {
                case 0: s = "+" + s; break;
                case 1: s = s + "0"; break;
                case 2: s = s.toUpperCase(); break;
                case 3: s = s.substring(r.nextInt(s.length())) + "- "; break;
                default:
            }
            String did;
            try {
                did = "" + Long.parseLong(s, radix);
                did += Integer.parseInt(s, radix) + Integer.toString((int) v, r.nextInt(40));
            } catch (NumberFormatException e) {
                did = e.getMessage();
            }
            h = h * 31 + did.hashCode();
            if (i % 1000 == 0) {
                out.append(Integer.toHexString(h)).append(' ');
            }
        }
        return out.toString();
    }
}
