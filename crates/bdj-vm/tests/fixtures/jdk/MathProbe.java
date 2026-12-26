// Prints JDK Math results as raw bits.
public class MathProbe {
    static void row(String label, Object v) {
        System.out.println("jdk/math#" + label + " = " + v);
    }
    static void fault(String label, Runnable r) {
        try {
            r.run();
            System.out.println("jdk/math#" + label + " = <no fault>");
        } catch (Throwable t) {
            System.out.println("jdk/math#" + label + " = "
                + t.getClass().getSimpleName() + ": " + t.getMessage());
        }
    }
    static long db(double x) { return Double.doubleToRawLongBits(x); }
    static int fb(float x) { return Float.floatToRawIntBits(x); }

    public static void main(String[] args) {
        row("absMinInt", Math.abs(Integer.MIN_VALUE));
        row("absMinLong", Math.abs(Long.MIN_VALUE));
        row("absNeg", Math.abs(-5) + Math.abs(Long.MIN_VALUE + 1));
        row("absFloat", fb(Math.abs(-1.5f)));
        row("absDouble", db(Math.abs(-2.5)));
        row("signumI", "" + Math.signum(-5.0f == -5.0f ? -5 : 0) + Math.signum(3));
        row("signumD", db(Math.signum(-2.5)) + "/" + db(Math.signum(0.0)) + "/" + db(Math.signum(Double.NaN)));
        row("signumF", fb(Math.signum(-1.5f)));
        row("signumL", Math.signum(Long.MIN_VALUE));

        row("maxNaN1", db(Math.max(Double.NaN, 1.0)));
        row("maxNaN2", db(Math.max(1.0, Double.NaN)));
        row("maxZero", db(Math.max(0.0, -0.0)));
        row("minZero", db(Math.min(0.0, -0.0)));
        row("maxInf", db(Math.max(Double.NEGATIVE_INFINITY, Double.POSITIVE_INFINITY)));
        row("minInf", db(Math.min(Double.NEGATIVE_INFINITY, Double.POSITIVE_INFINITY)));
        row("maxInt", Math.max(Integer.MIN_VALUE, 5) + "/" + Math.max(-5L, Long.MIN_VALUE));
        row("maxFloat", fb(Math.max(1.5f, Float.NaN)));
        row("minFloat", fb(Math.min(Float.NaN, -2.5f)));

        row("floor", db(Math.floor(-0.1)) + "/" + db(Math.floor(2.5)) + "/" + db(Math.floor(-0.0)));
        row("ceil", db(Math.ceil(0.1)) + "/" + db(Math.ceil(-2.5)) + "/" + db(Math.ceil(0.0)));
        row("roundHalf", Math.round(-0.5d) + "/" + Math.round(2.5d) + "/" + Math.round(-2.5d));
        row("roundEdges", Math.round(Double.MIN_VALUE) + "/" + Math.round(Double.MAX_VALUE) + "/" + Math.round(-1.5d));
        row("roundF", Math.round(-0.5f) + "/" + Math.round(2.5f) + "/" + Math.round(Float.NaN));

        row("floorDiv", Math.floorDiv(-5, 2) + "/" + Math.floorDiv(5, -2) + "/" + Math.floorDiv(-5, -2));
        row("floorDivMin", Math.floorDiv(Integer.MIN_VALUE, -1) + "/" + Math.floorDiv(Integer.MIN_VALUE, 3));
        row("floorMod", Math.floorMod(-5, 3) + "/" + Math.floorMod(5, -3) + "/" + Math.floorMod(-5, -3));
        row("floorModMin", Math.floorMod(Integer.MIN_VALUE, -1) + "/" + Math.floorMod(Integer.MIN_VALUE, 7));
        row("floorDivLong", Math.floorDiv(Long.MIN_VALUE, -1) + "/" + Math.floorMod(Long.MIN_VALUE, -1));

        fault("addExactInt", () -> Math.addExact(Integer.MAX_VALUE, 1));
        fault("subExactInt", () -> Math.subtractExact(Integer.MIN_VALUE, -1));
        fault("mulExactInt", () -> Math.multiplyExact(100000, 100000));
        fault("addExactLong", () -> Math.addExact(Long.MAX_VALUE, 1));
        fault("subExactLong", () -> Math.subtractExact(Long.MIN_VALUE, -1));
        fault("mulExactLong", () -> Math.multiplyExact(1L << 32, 1L << 32));
        fault("toIntExact", () -> Math.toIntExact((long) Integer.MAX_VALUE + 1));
        row("exactOk", Math.addExact(2, 3) + "/" + Math.subtractExact(5, 3) + "/" + Math.multiplyExact(4, 5));

        row("ieeeRem", db(Math.IEEEremainder(3.0, 2.0)));
        row("ieeeRemPi", db(Math.IEEEremainder(Math.PI, 2.0)));
        row("ieeeRemNeg", db(Math.IEEEremainder(-3.0, 2.0)));
        row("ieeeRemTie", db(Math.IEEEremainder(1.0, 2.0)));
        row("hypot", db(Math.hypot(3.0, 4.0)));
        row("hypotInf", db(Math.hypot(Double.POSITIVE_INFINITY, 1.0)));
        row("hypotNaN", db(Math.hypot(Double.NaN, 0.0)));

        row("sqrt", db(Math.sqrt(4.0)) + "/" + db(Math.sqrt(-1.0)) + "/" + db(Math.sqrt(Double.NaN)));
        row("powTwo", db(Math.pow(2.0, 10.0)));
        row("powNeg", db(Math.pow(-2.0, 3.0)));
        row("powZero", db(Math.pow(0.0, 0.0)));
        row("powOverflow", db(Math.pow(2.0, 1024.0)));

        double[] xs = { 0.5, 1.0, 2.0, 0.25, 3.0, 10.0, 0.1, 1.5, 7.0, 100.0,
                        0.001, 1e6, 2.718281828459045, 3.141592653589793 };
        for (double x : xs) {
            row("trigSin_" + x, db(Math.sin(x)));
            row("trigCos_" + x, db(Math.cos(x)));
            row("trigTan_" + x, db(Math.tan(x)));
            row("exp_" + x, db(Math.exp(x)));
            row("log_" + x, db(Math.log(x)));
            row("log10_" + x, db(Math.log10(x)));
            row("cbrt_" + x, db(Math.cbrt(x)));
            row("sqrt_" + x, db(Math.sqrt(x)));
            row("pow_" + x, db(Math.pow(x, 2.5)));
        }
        double[] ys = { -1.0, -0.5, 0.0, 0.5, 1.0, 2.0 };
        for (double y : ys) {
            row("asin_" + y, db(Math.asin(y)));
            row("acos_" + y, db(Math.acos(y)));
            row("atan_" + y, db(Math.atan(y)));
            row("atan2_" + y, db(Math.atan2(y, 2.0)));
        }

        boolean inRange = true;
        for (int i = 0; i < 1000; i++) {
            double r = Math.random();
            if (!(r >= 0.0 && r < 1.0)) inRange = false;
        }
        row("randomRange", inRange);

        fault("subExactIntOv", () -> Math.subtractExact(Integer.MAX_VALUE, -1));
        fault("subExactLongOv", () -> Math.subtractExact(Long.MIN_VALUE, 1));
        fault("addExactIntNeg", () -> Math.addExact(Integer.MIN_VALUE, -1));
        fault("addExactLongNeg", () -> Math.addExact(Long.MIN_VALUE, -1));
        fault("mulExactIntOv", () -> Math.multiplyExact(Integer.MAX_VALUE, 2));
        fault("mulExactLongOv", () -> Math.multiplyExact(Long.MIN_VALUE, 2));
        row("ieeeRem25", db(Math.IEEEremainder(2.5, 1.0)));
        row("ieeeRemNeg25", db(Math.IEEEremainder(-2.5, 1.0)));
        row("ieeeRemHalf", db(Math.IEEEremainder(0.5, 2.0)));
        row("ieeeRemExact", db(Math.IEEEremainder(4.0, 2.0)));
        row("hypotBig", db(Math.hypot(1e200, 1e200)));
        row("hypotSmall", db(Math.hypot(1e-200, 1e-200)));
        row("hypot12", db(Math.hypot(1.0, 2.0)));
        row("hypotZero", db(Math.hypot(0.0, 0.0)));
        row("hypotNeg", db(Math.hypot(-3.0, 4.0)));
        row("hypotOverflow", db(Math.hypot(1e308, 1e308)));
        row("powNegFrac", db(Math.pow(-2.0, 2.5)));
        row("powZeroNeg", db(Math.pow(0.0, -1.0)));
        row("powNegZero", db(Math.pow(-0.0, 2.0)));
        row("powNegInf", db(Math.pow(Double.NEGATIVE_INFINITY, 3.0)));
        row("powNaN", db(Math.pow(Double.NaN, 0.0)));
        row("expInf", db(Math.exp(Double.POSITIVE_INFINITY)));
        row("expNegInf", db(Math.exp(Double.NEGATIVE_INFINITY)));
        row("logZero", db(Math.log(0.0)));
        row("logNeg", db(Math.log(-1.0)));
        row("log10Zero", db(Math.log10(0.0)));
        row("tanInf", db(Math.tan(Double.POSITIVE_INFINITY)));
        row("sinNaN", db(Math.sin(Double.NaN)));
        row("cosZero", db(Math.cos(0.0)));
        row("tanZero", db(Math.tan(0.0)));
        row("cbrtNeg", db(Math.cbrt(-8.0)));
        row("cbrtNaN", db(Math.cbrt(Double.NaN)));
        row("cbrtInf", db(Math.cbrt(Double.POSITIVE_INFINITY)));
        row("floorInf", db(Math.floor(Double.POSITIVE_INFINITY)));
        row("ceilNegInf", db(Math.ceil(Double.NEGATIVE_INFINITY)));
        row("floorNaN", db(Math.floor(Double.NaN)));
        row("roundInf", Math.round(Double.POSITIVE_INFINITY));
        row("roundNegInf", Math.round(Double.NEGATIVE_INFINITY));
        row("sqrtZero", db(Math.sqrt(0.0)));
        row("sqrtInf", db(Math.sqrt(Double.POSITIVE_INFINITY)));
        row("signumNegZero", db(Math.signum(-0.0)));
        row("absNegZero", db(Math.abs(-0.0)));
        row("absNegZeroF", fb(Math.abs(-0.0f)));
        row("floorDiv2", Math.floorDiv(7, -2) + "/" + Math.floorMod(7, -2));
        row("ieeeRemBigQ", db(Math.IEEEremainder(1e17, 3.0)));
        row("ieeeRemBigQ2", db(Math.IEEEremainder(1e300, 7.0)));
        row("floorDiv3", Math.floorDiv(-7, 2) + "/" + Math.floorMod(-7, 2));
        row("floorDivLong2", Math.floorDiv(7L, -2L) + "/" + Math.floorMod(7L, -2L));
    }
}