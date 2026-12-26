// Prints the JDK's wrapper class caches, parsing, formatting and comparisons.
public class Wrap {
    static void id(String label, boolean v) {
        System.out.println("jdk/wrap#" + label + " = " + v);
    }
    static void row(String label, Object v) {
        System.out.println("jdk/wrap#" + label + " = " + v);
    }
    static void fault(String label, Runnable r) {
        try {
            r.run();
            System.out.println("jdk/wrap#" + label + " = <no fault>");
        } catch (Throwable t) {
            System.out.println("jdk/wrap#" + label + " = "
                + t.getClass().getSimpleName() + ": " + t.getMessage());
        }
    }
    interface Throwing {
        Object get();
    }
    static void tryRow(String label, Throwing t) {
        try {
            row(label, t.get());
        } catch (Throwable e) {
            row(label, e.getClass().getSimpleName() + ": " + e.getMessage());
        }
    }

    public static void main(String[] args) {
        id("intCacheNegBound", Integer.valueOf(-129) != Integer.valueOf(-129));
        id("intCacheMin", Integer.valueOf(-128) == Integer.valueOf(-128));
        id("intCacheZero", Integer.valueOf(0) == Integer.valueOf(0));
        id("intCachePos", Integer.valueOf(127) == Integer.valueOf(127));
        id("intCachePosBound", Integer.valueOf(128) != Integer.valueOf(128));
        id("longCacheNegBound", Long.valueOf(-129) != Long.valueOf(-129));
        id("longCacheMin", Long.valueOf(-128) == Long.valueOf(-128));
        id("longCacheMax", Long.valueOf(127) == Long.valueOf(127));
        id("longCachePosBound", Long.valueOf(128) != Long.valueOf(128));
        id("longCacheBig", Long.valueOf(1000) != Long.valueOf(1000));
        id("byteCacheAll", Byte.valueOf((byte) -1) == Byte.valueOf((byte) -1));
        id("byteCachePos", Byte.valueOf((byte) 127) == Byte.valueOf((byte) 127));
        id("byteCacheNeg", Byte.valueOf((byte) -128) == Byte.valueOf((byte) -128));
        id("shortCacheOne", Short.valueOf((short) 1) == Short.valueOf((short) 1));
        id("shortCacheMax", Short.valueOf((short) 32767) == Short.valueOf((short) 32767));
        id("charCacheLo", Character.valueOf((char) 0) == Character.valueOf((char) 0));
        id("charCacheHi", Character.valueOf((char) 127) == Character.valueOf((char) 127));
        id("charCacheBound", Character.valueOf((char) 128) != Character.valueOf((char) 128));
        id("boolTrue", Boolean.TRUE == Boolean.valueOf(true));
        id("boolFalse", Boolean.FALSE == Boolean.valueOf(false));
        id("boolValueOf", Boolean.valueOf(true) == Boolean.valueOf(true));
        id("floatValueOf", Float.valueOf(1.5f) != Float.valueOf(1.5f));
        id("doubleValueOf", Double.valueOf(1.5) != Double.valueOf(1.5));
        id("boxedNonNull", Integer.valueOf(5) != null);

        fault("parseLeadSpace", () -> Integer.parseInt(" 1"));
        fault("parseTrailSpace", () -> Integer.parseInt("1 "));
        row("parsePlus", Integer.parseInt("+123"));
        row("parseNeg", Integer.parseInt("-123"));
        row("parseZeroPad", Integer.parseInt("007"));
        row("parseMax", Integer.parseInt("2147483647"));
        row("parseMin", Integer.parseInt("-2147483648"));
        row("parseRadixHex", Integer.parseInt("ff", 16));
        row("parseRadixUpper", Integer.parseInt("FF", 16));
        row("parseRadix36", Integer.parseInt("zz", 36));
        row("parseRadix2", Integer.parseInt("-101", 2));
        row("parseLongMin", Long.parseLong("-9223372036854775808"));
        row("parseByteMax", Byte.parseByte("127"));
        row("parseShortMax", Short.parseShort("32767"));
        row("parseDouble", Double.parseDouble("1.5"));
        row("parseDoubleNaN", Double.parseDouble("NaN"));
        row("parseDoubleNegInf", Double.parseDouble("-Infinity"));
        row("parseDoubleInf", Double.parseDouble("Infinity"));
        row("parseFloatNaN", Float.parseFloat("NaN"));
        row("parseDoubleHex", Double.parseDouble("0x1p3"));

        fault("nfeAlpha", () -> Integer.parseInt("abc"));
        fault("nfeEmpty", () -> Integer.parseInt(""));
        fault("nfeOverflow", () -> Integer.parseInt("2147483648"));
        fault("nfeUnderflow", () -> Integer.parseInt("-2147483649"));
        fault("nfeLongOverflow", () -> Long.parseLong("9223372036854775808"));
        fault("nfeByteOverflow", () -> Byte.parseByte("128"));
        fault("nfeShortOverflow", () -> Short.parseShort("32768"));
        fault("nfeRadixBad", () -> Integer.parseInt("gg", 16));
        fault("nfeRadixLow", () -> Integer.parseInt("1", 1));
        fault("nfeRadixHigh", () -> Integer.parseInt("1", 37));
        fault("nfeRadixNeg", () -> Integer.parseInt("1", -2));
        fault("nfeValueOfStr", () -> Integer.valueOf("xyz"));
        fault("nfeNull", () -> Integer.parseInt(null));

        row("toStringMin", Integer.toString(Integer.MIN_VALUE));
        row("toStringHex", Integer.toString(255, 16));
        row("toStringNegHex", Integer.toString(-255, 16));
        row("toStringRadix7", Integer.toString(-255, 7));
        row("toStringRadix36", Integer.toString(-255, 36));
        fault("toStringRadix1", () -> Integer.toString(5, 1));
        fault("toStringRadix37", () -> Integer.toString(5, 37));
        tryRow("toStringRadix1Val", () -> Integer.toString(5, 1));
        tryRow("toStringRadix37Val", () -> Integer.toString(5, 37));
        tryRow("toStringRadix0Val", () -> Integer.toString(5, 0));
        row("toStringMinHex", Integer.toString(Integer.MIN_VALUE, 16));
        row("toStringLongMin", Long.toString(Long.MIN_VALUE));
        row("toStringBool", Boolean.toString(true));
        row("toStringChar", Character.toString('A'));
        row("valueOfInt", Integer.valueOf(42).toString());
        row("valueOfByte", Byte.valueOf((byte) -5).toString());
        row("valueOfShort", Short.valueOf((short) -5).toString());
        row("valueOfLong", Long.valueOf(-5).toString());
        row("valueOfFloat", Float.valueOf(0.5f).toString());
        row("valueOfDouble", Double.valueOf(-0.25).toString());

        row("cmpInt", Integer.compare(Integer.MIN_VALUE, -1));
        row("cmpIntEq", Integer.compare(5, 5));
        row("cmpLong", Long.compare(Long.MIN_VALUE, -1L));
        row("cmpDouble0", Double.compare(0.0, -0.0));
        row("cmpDoubleNaN", Double.compare(Double.NaN, Double.NaN));
        row("cmpFloat", Float.compare(1.5f, 2.5f));
        row("cmpTo", Integer.valueOf(-5).compareTo(Integer.valueOf(3)));
        row("cmpChar", Character.compare('a', 'B'));
        row("hashInt", Integer.valueOf(-5).hashCode());
        row("hashLong", Long.valueOf(7L).hashCode());
        row("hashBool", Boolean.valueOf(true).hashCode());
        row("hashChar", Character.valueOf('x').hashCode());
        id("eqInt", Integer.valueOf(5).equals(Integer.valueOf(5)));
        id("eqIntLong", Integer.valueOf(5).equals(Long.valueOf(5)));
        id("eqNull", Integer.valueOf(5).equals(null));
        id("eqCacheShape", Integer.valueOf(5) == Integer.valueOf(5));

        row("maxValue", Integer.MAX_VALUE);
        row("minValue", Integer.MIN_VALUE);
        row("sizeBytes", Integer.SIZE + Integer.BYTES + Long.BYTES);
        row("unbox", Integer.valueOf(9).intValue() + Long.valueOf(9L).longValue()
            + Byte.valueOf((byte) 1).byteValue() + Short.valueOf((short) 1).shortValue());
        row("unboxFloat", Float.valueOf(1.5f).floatValue() == 1.5f
            && Double.valueOf(2.5).doubleValue() == 2.5);
        row("ctorShape", new Integer(3).intValue() + new Long(4L).longValue());
        id("numberSuper", Integer.valueOf(1) instanceof Number);
        row("valueOfStrRound", Integer.valueOf("-42").intValue());

        id("shortCacheNegBound", Short.valueOf((short) -129) != Short.valueOf((short) -129));
        id("shortCacheMin", Short.valueOf((short) -128) == Short.valueOf((short) -128));
        id("shortCachePosBound", Short.valueOf((short) 128) != Short.valueOf((short) 128));
        row("parseBoolTrue", Boolean.parseBoolean("true"));
        row("parseBoolUpper", Boolean.parseBoolean("TRUE"));
        row("parseBoolMixed", Boolean.parseBoolean("True"));
        row("parseBoolSpace", Boolean.parseBoolean(" true"));
        row("parseBoolT", Boolean.parseBoolean("t"));
        row("parseBoolTruex", Boolean.parseBoolean("truex"));
        row("parseBoolEmpty", Boolean.parseBoolean(""));
        row("parseBoolNull", Boolean.parseBoolean(null));
        row("unboxIntAll", Integer.valueOf(5).longValue() + (int) Integer.valueOf(5).doubleValue()
            + Integer.valueOf(5).byteValue() + Integer.valueOf(5).shortValue()
            + (int) Integer.valueOf(5).floatValue());
        row("unboxLongAll", Long.valueOf(7L).intValue() + (int) Long.valueOf(7L).doubleValue()
            + Long.valueOf(7L).byteValue() + Long.valueOf(7L).shortValue()
            + (int) Long.valueOf(7L).floatValue());
        row("unboxFloatInt", (int) Float.valueOf(2.7f).intValue()
            + (int) Float.valueOf(-2.7f).intValue()
            + Float.valueOf(2.5f).floatValue());
        row("unboxDoubleInt", (int) Double.valueOf(2.7).intValue()
            + (int) Double.valueOf(-2.7).intValue());
        row("unboxByteShort", Byte.valueOf((byte) 5).shortValue()
            + Short.valueOf((short) 5).byteValue());
        row("cmpToDouble", Double.valueOf(1.5).compareTo(Double.valueOf(2.5)));
        row("cmpToFloat", Float.valueOf(1.5f).compareTo(Float.valueOf(2.5f)));
        row("cmpToBool", Boolean.TRUE.compareTo(Boolean.FALSE));
        row("parseRadixPlus", Integer.parseInt("+ff", 16));
        row("parseRadixNegZero", Integer.parseInt("-0", 16));
        row("valueOfLongStr", Long.valueOf("-42"));
        row("valueOfByteStr", Byte.valueOf("12"));
        row("valueOfShortStr", Short.valueOf("12"));
        row("longToStringRadix1", Long.toString(5L, 1));
        row("longToStringRadix37", Long.toString(5L, 37));
        row("longToStringRadix16", Long.toString(-255L, 16));
        row("toStringMinHexLong", Long.toString(Long.MIN_VALUE, 16));

        row("pdOneDot", Double.parseDouble("1."));
        fault("pdDotFive", () -> Double.parseDouble(".5"));
        row("pdExp999", Double.parseDouble("1e999"));
        row("pdExpNeg999", Double.parseDouble("1e-999"));
        row("pdNegZero", Double.parseDouble("-0.0"));
        row("pdPlus", Double.parseDouble("+1.5"));
        fault("pdSuffixF", () -> Double.parseDouble("1.5f"));
        fault("pdSuffixD", () -> Double.parseDouble("1.5d"));
        fault("pdInfLower", () -> Double.parseDouble("infinity"));
        fault("pdInfUpper", () -> Double.parseDouble("INF"));
        fault("pdInfShort", () -> Double.parseDouble("inf"));
        fault("pdNaNLower", () -> Double.parseDouble("nan"));
        fault("pdNaNUpper", () -> Double.parseDouble("NAN"));
        fault("pdNaNx", () -> Double.parseDouble("NaNx"));
        row("pdHexFrac", Double.parseDouble("0x1.8p1"));
        fault("pdHexNoP", () -> Double.parseDouble("0x10"));
        row("pdZeroExp", Double.parseDouble("0e0"));
        row("pdNegExp", Double.parseDouble("-1E2"));
        fault("pdOnlyPlus", () -> Double.parseDouble("+"));
        fault("pdOnlyMinus", () -> Double.parseDouble("-"));
        fault("pdSpace", () -> Double.parseDouble(" "));
        fault("pdTwoDots", () -> Double.parseDouble("1.5.2"));
        fault("pdUnderscore", () -> Double.parseDouble("1_000.5"));
        row("pdAlpha", Double.parseDouble("1e5"));
        row("pfOneDot", Float.parseFloat("1."));
        row("pfHex", Float.parseFloat("0x1p3"));
        row("pfInf", Float.parseFloat("Infinity"));
        fault("pfNaNx", () -> Float.parseFloat("nanx"));
        row("pfExp999", Float.parseFloat("1e999"));
        row("pdValueOfNeg", Double.valueOf("-2.5"));
        fault("pdAlpha2", () -> Double.parseDouble("1.2.3"));

        row("pdPlusInf", Double.parseDouble("+Infinity"));
        row("pdNegNaN", Double.parseDouble("-NaN"));
        fault("pdExpTrail", () -> Double.parseDouble("1e"));
        fault("pdDotExp", () -> Double.parseDouble("1.2e"));
        fault("pdOnlyHex", () -> Double.parseDouble("0x"));
        fault("pdHexP", () -> Double.parseDouble("0x1p"));
        fault("pdHexBadDigit", () -> Double.parseDouble("0x1g0p0"));
        row("pdSuffixUpperF", Double.parseDouble("1.5F"));
        fault("pdSpaceIn", () -> Double.parseDouble("1 2"));
        row("pdTabLead", Double.parseDouble("\t1"));
        row("pdSpaceLead", Double.parseDouble(" 1"));
        row("pdSpaceTrail", Double.parseDouble("1 "));
        row("pdNewlineLead", Double.parseDouble("\n1"));
        fault("pdOnlyDot", () -> Double.parseDouble("."));
        row("pdSignDot", Double.parseDouble("+.5"));
        row("pdHexUpperXP", Double.parseDouble("0X1P3"));
        fault("pdSuffixOnly", () -> Double.parseDouble("f"));
        row("pdNaNTrailSpace", Double.parseDouble("NaN "));
        row("pdInfTrailSpace", Double.parseDouble("Infinity "));
        fault("pfEmpty", () -> Float.parseFloat(""));
        row("pfDotFive", Float.parseFloat(".5"));
        row("pfSuffix", Float.parseFloat("1.5f"));
        fault("pfInfUpper", () -> Float.parseFloat("INF"));
        fault("intRadixOv16", () -> Integer.parseInt("ffffffffffff", 16));
        fault("longRadixOv16", () -> Long.parseLong("7fffffffffffffff0", 16));
        fault("byteRadixOv16", () -> Byte.parseByte("8888", 16));
        fault("byteRadix16Bad", () -> Byte.parseByte("zz", 16));
        fault("byteRadix10Bad", () -> Byte.parseByte("1x"));
        fault("shortRadixOv10", () -> Short.parseShort("99999", 10));
        row("longRadix16Ok", Long.parseLong("1a", 16));
        fault("longRadix1", () -> Long.parseLong("1", 1));
        fault("intRadix0", () -> Integer.parseInt("1", 0));
        fault("intPlusOnly16", () -> Integer.parseInt("+", 16));
        fault("intRadix10Bad16mix", () -> Integer.parseInt("-+1"));
        fault("intRadix2Bad", () -> Integer.parseInt("102", 2));
        row("intRadix36Z", Integer.parseInt("Z", 36));
    }
}