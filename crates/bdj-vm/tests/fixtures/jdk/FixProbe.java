// Prints JDK answers for max, min, round, pow and number parsing edge cases.
public class FixProbe {
    static void row(String label, Object v) {
        System.out.println("jdk/fix#" + label + " = " + v);
    }
    static long db(double x) { return Double.doubleToRawLongBits(x); }
    static int fb(float x) { return Float.floatToRawIntBits(x); }

    public static void main(String[] args) {
        row("maxNegNegZero", Long.toHexString(db(Math.max(-0.0, -0.0))));
        row("maxZeroNegZero", Long.toHexString(db(Math.max(0.0, -0.0))));
        row("maxNegZeroZero", Long.toHexString(db(Math.max(-0.0, 0.0))));
        row("maxZeroZero", Long.toHexString(db(Math.max(0.0, 0.0))));
        row("minNegNegZero", Long.toHexString(db(Math.min(-0.0, -0.0))));
        row("minZeroNegZero", Long.toHexString(db(Math.min(0.0, -0.0))));
        row("minNegZeroZero", Long.toHexString(db(Math.min(-0.0, 0.0))));
        row("maxFNegNegZero", Integer.toHexString(fb(Math.max(-0.0f, -0.0f))));
        row("maxFZeroNegZero", Integer.toHexString(fb(Math.max(0.0f, -0.0f))));
        row("minFNegNegZero", Integer.toHexString(fb(Math.min(-0.0f, -0.0f))));
        row("minFZeroNegZero", Integer.toHexString(fb(Math.min(0.0f, -0.0f))));

        double tie = 0.49999999999999994;
        row("roundTie", Math.round(tie));
        row("roundTieDown", Math.round(Math.nextDown(tie)));
        row("roundTieUp", Math.round(Math.nextUp(tie)));
        row("roundTieFormula", Math.floor(tie + 0.5));
        row("roundHalf", Math.round(0.5) + "/" + Math.round(-0.5));
        row("roundBigTie", Math.round(4503599627370495.5) + "/" + Math.round(-4503599627370495.5));
        row("roundIntExact", Math.round(-3.0) + "/" + Math.round(3.0));
        row("roundF", Math.round(0.49999997f) + "/" + Math.round(-0.49999997f));
        row("roundFTie", Math.round(0.5f) + "/" + Math.round(-0.5f) + "/" + Math.round(2.5f) + "/" + Math.round(-2.5f));

        row("powOneNaN", Long.toHexString(db(Math.pow(1.0, Double.NaN))));
        row("powNegOneNaN", Long.toHexString(db(Math.pow(-1.0, Double.NaN))));
        row("powNaNNilZero", Long.toHexString(db(Math.pow(Double.NaN, 0.0))));
        row("powNaNTwo", Long.toHexString(db(Math.pow(Double.NaN, 2.0))));
        row("powNaNNaN", Long.toHexString(db(Math.pow(Double.NaN, Double.NaN))));
        row("powTwoNaN", Long.toHexString(db(Math.pow(2.0, Double.NaN))));
        row("powInfNaN", Long.toHexString(db(Math.pow(Double.POSITIVE_INFINITY, Double.NaN))));
        row("powNegInfNaN", Long.toHexString(db(Math.pow(Double.NEGATIVE_INFINITY, Double.NaN))));
        row("powZeroNaN", Long.toHexString(db(Math.pow(0.0, Double.NaN))));
        row("powNegZeroNaN", Long.toHexString(db(Math.pow(-0.0, Double.NaN))));
        row("powZeroZero", Long.toHexString(db(Math.pow(0.0, 0.0))));
        row("powNegOneZero", Long.toHexString(db(Math.pow(-1.0, 0.0))));
        row("powNegOneHalf", Long.toHexString(db(Math.pow(-1.0, 0.5))));
        // JDK 27 answers NaN for these, not the 1.0 of the javadoc and of C.
        row("powOnePosInf", Long.toHexString(db(Math.pow(1.0, Double.POSITIVE_INFINITY))));
        row("powOneNegInf", Long.toHexString(db(Math.pow(1.0, Double.NEGATIVE_INFINITY))));
        row("powNegOnePosInf", Long.toHexString(db(Math.pow(-1.0, Double.POSITIVE_INFINITY))));
        row("powNegOneNegInf", Long.toHexString(db(Math.pow(-1.0, Double.NEGATIVE_INFINITY))));
        row("powNegBaseFrac", Long.toHexString(db(Math.pow(-2.0, 0.5))));
        row("powNegZeroFrac", Long.toHexString(db(Math.pow(-0.0, 0.5))));

        row("pdHexSub1", Long.toHexString(db(Double.parseDouble("0x1p-1074"))));
        row("pdHexSub1Long", Long.toHexString(db(Double.parseDouble("0x0.0000000000001p-1022"))));
        row("pdHexSubInexact", Long.toHexString(db(Double.parseDouble("0x1.0000000000001p-1074"))));
        row("pdHexSub2", Long.toHexString(db(Double.parseDouble("0x1p-1073"))));
        row("pdHexHalfUlp", Long.toHexString(db(Double.parseDouble("0x1.8p-1075"))));
        row("pdHexZero", Long.toHexString(db(Double.parseDouble("0x1p-1075"))));
        row("pdHexNegZero", Long.toHexString(db(Double.parseDouble("-0x1p-1075"))));
        row("pdHexMinNorm", Long.toHexString(db(Double.parseDouble("0x1p-1022"))));
        row("pdHexSubMid", Long.toHexString(db(Double.parseDouble("0x0.8p-1022"))));
        row("pdHexNormBig", Long.toHexString(db(Double.parseDouble("0x1.8p3"))));
        row("pdHexOverflow", Long.toHexString(db(Double.parseDouble("0x1p1024"))));
        row("pdDecSub1", Long.toHexString(db(Double.parseDouble("4.9E-324"))));
        row("pdDecSub2", Long.toHexString(db(Double.parseDouble("1e-323"))));
        row("pdDecSubMid", Long.toHexString(db(Double.parseDouble("2.4e-323"))));
        row("pdDecUnder", Long.toHexString(db(Double.parseDouble("1e-324"))));
        row("pdDecMinNorm", Long.toHexString(db(Double.parseDouble("2.2250738585072014e-308"))));
        row("pfHexSub1", Integer.toHexString(fb(Float.parseFloat("0x1p-149"))));
        row("pfHexMinNorm", Integer.toHexString(fb(Float.parseFloat("0x1p-126"))));
        row("pfHexZero", Integer.toHexString(fb(Float.parseFloat("0x1p-150"))));
        row("pfHexNegZero", Integer.toHexString(fb(Float.parseFloat("-0x1p-150"))));
        row("pfDecSub1", Integer.toHexString(fb(Float.parseFloat("1.4e-45"))));
        row("pfDecSubMid", Integer.toHexString(fb(Float.parseFloat("7e-45"))));
        row("pfDecUnder", Integer.toHexString(fb(Float.parseFloat("1e-45"))));

        row("parseFullwidth", safeInt(() -> Integer.parseInt("４２")));
        row("parseLongFullwidth", safeLong(() -> Long.parseLong("１２３")));
        row("parseArabic", safeInt(() -> Integer.parseInt("١٢")));
        row("parseMixedAscii", safeInt(() -> Integer.parseInt("1２")));
        row("digitFullwidth", Character.digit('４', 10));
    }
    static String safeInt(java.util.function.IntSupplier s) {
        try { return "" + s.getAsInt(); } catch (NumberFormatException e) { return "NFE"; }
    }
    static String safeLong(java.util.function.LongSupplier s) {
        try { return "" + s.getAsLong(); } catch (NumberFormatException e) { return "NFE"; }
    }
}
