package exec;

/**
 * Run on a JDK by gen.sh to print expected.txt, one line per call. Floats and doubles print as raw
 * bits.
 */
public class Expected {

    static String fb(float x) {
        return Integer.toString(java.lang.Float.floatToRawIntBits(x));
    }

    static String db(double x) {
        return Long.toString(java.lang.Double.doubleToRawLongBits(x));
    }

    static String ia(int[] a) {
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < a.length; i++) {
            if (i > 0) sb.append(',');
            sb.append(a[i]);
        }
        return sb.append(']').toString();
    }

    static void faultRow(String label, java.util.function.IntSupplier call) {
        try {
            int v = call.getAsInt();
            System.out.println(label + " - = " + v + " (NO FAULT!)");
        } catch (Throwable t) {
            System.out.println(label + " - = " + t.getClass().getSimpleName());
        }
    }

    interface IoCall {
        int get() throws Exception;
    }

    static void faultRowEx(String label, IoCall call) {
        try {
            int v = call.get();
            System.out.println(label + " - = " + v + " (NO FAULT!)");
        } catch (Throwable t) {
            System.out.println(label + " - = " + t.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        System.out.println("Calc.mulAdd 3 4 5 = " + Calc.mulAdd(3, 4, 5));
        System.out.println("Calc.mulAdd -100000 100000 -7 = " + Calc.mulAdd(-100000, 100000, -7));
        System.out.println("Calc.mulAdd 65536 65536 65536 = " + Calc.mulAdd(65536, 65536, 65536));
        System.out.println("Calc.mulAdd 2147483647 1 -1 = " + Calc.mulAdd(Integer.MAX_VALUE, 1, -1));

        System.out.println("Calc.divRem 7 2 = " + Calc.divRem(7, 2));
        System.out.println("Calc.divRem -7 2 = " + Calc.divRem(-7, 2));
        System.out.println("Calc.divRem 7 -2 = " + Calc.divRem(7, -2));
        System.out.println("Calc.divRem -2147483648 -1 = " + Calc.divRem(Integer.MIN_VALUE, -1));
        System.out.println("Calc.divRem -2147483648 1 = " + Calc.divRem(Integer.MIN_VALUE, 1));
        System.out.println("Calc.divRem -2147483647 -1 = " + Calc.divRem(Integer.MIN_VALUE + 1, -1));
        System.out.println("Calc.divRem 0 -5 = " + Calc.divRem(0, -5));

        System.out.println("Calc.divRemLong -100 7 = " + Calc.divRemLong(-100, 7));
        System.out.println("Calc.divRemLong 100 -7 = " + Calc.divRemLong(100, -7));
        System.out.println("Calc.divRemLong -9223372036854775808 -1 = " + Calc.divRemLong(Long.MIN_VALUE, -1));
        System.out.println("Calc.divRemLong -9223372036854775808 3 = " + Calc.divRemLong(Long.MIN_VALUE, 3));
        System.out.println("Calc.divRemLong 9223372036854775807 -1 = " + Calc.divRemLong(Long.MAX_VALUE, -1));

        System.out.println("Calc.floatBits " + fb(1.5f) + " " + fb(-2.25f) + " = " + Calc.floatBits(1.5f, -2.25f));
        System.out.println("Calc.floatBits " + fb(0.0f) + " " + fb(0.0f) + " = " + Calc.floatBits(0.0f, 0.0f));
        System.out.println("Calc.floatBits " + fb(-0.0f) + " " + fb(0.0f) + " = " + Calc.floatBits(-0.0f, 0.0f));
        System.out.println("Calc.floatBits " + fb(-0.0f) + " " + fb(-0.0f) + " = " + Calc.floatBits(-0.0f, -0.0f));
        System.out.println("Calc.floatBits " + fb(1e38f) + " " + fb(1e38f) + " = " + Calc.floatBits(1e38f, 1e38f));
        System.out.println("Calc.floatBits " + fb(Float.NaN) + " " + fb(0.0f) + " = " + Calc.floatBits(Float.NaN, 0.0f));
        System.out.println("Calc.floatBits " + fb(Float.POSITIVE_INFINITY) + " " + fb(Float.POSITIVE_INFINITY) + " = "
            + Calc.floatBits(Float.POSITIVE_INFINITY, Float.POSITIVE_INFINITY));
        System.out.println("Calc.floatBits " + fb(Float.MIN_VALUE) + " " + fb(Float.MIN_VALUE) + " = "
            + Calc.floatBits(Float.MIN_VALUE, Float.MIN_VALUE));
        System.out.println("Calc.floatBits " + fb(Float.MAX_VALUE) + " " + fb(Float.MAX_VALUE) + " = "
            + Calc.floatBits(Float.MAX_VALUE, Float.MAX_VALUE));
        System.out.println("Calc.floatBits " + fb(1.0f) + " " + fb(Float.NaN) + " = " + Calc.floatBits(1.0f, Float.NaN));

        System.out.println("Calc.doubleBits " + db(1.5) + " " + db(-2.25) + " = " + Calc.doubleBits(1.5, -2.25));
        System.out.println("Calc.doubleBits " + db(-0.0) + " " + db(0.0) + " = " + Calc.doubleBits(-0.0, 0.0));
        System.out.println("Calc.doubleBits " + db(Double.NaN) + " " + db(1.0) + " = " + Calc.doubleBits(Double.NaN, 1.0));
        System.out.println("Calc.doubleBits " + db(Double.MAX_VALUE) + " " + db(Double.MAX_VALUE) + " = "
            + Calc.doubleBits(Double.MAX_VALUE, Double.MAX_VALUE));
        System.out.println("Calc.doubleBits " + db(-Double.MAX_VALUE) + " " + db(Double.MAX_VALUE) + " = "
            + Calc.doubleBits(-Double.MAX_VALUE, Double.MAX_VALUE));

        System.out.println("Calc.cmpEdges 5 5 = " + Calc.cmpEdges(5, 5));
        System.out.println("Calc.cmpEdges -2147483648 2147483647 = " + Calc.cmpEdges(Integer.MIN_VALUE, Integer.MAX_VALUE));
        System.out.println("Calc.cmpEdges 0 0 = " + Calc.cmpEdges(0, 0));
        System.out.println("Calc.cmpEdges -7 3 = " + Calc.cmpEdges(-7, 3));
        System.out.println("Calc.cmpEdges 2147483647 -2147483648 = " + Calc.cmpEdges(Integer.MAX_VALUE, Integer.MIN_VALUE));

        System.out.println("Calc.conversions -1 9223372036854775807 " + fb(1.5f) + " " + db(-2.5) + " = "
            + Calc.conversions(-1, Long.MAX_VALUE, 1.5f, -2.5));
        System.out.println("Calc.conversions 2147483647 -1 " + fb(-0.0f) + " " + db(0.0) + " = "
            + Calc.conversions(Integer.MAX_VALUE, -1, -0.0f, 0.0));
        System.out.println("Calc.conversions 123456789 0 " + fb(Float.MAX_VALUE) + " " + db(Double.MIN_VALUE) + " = "
            + Calc.conversions(123456789, 0, Float.MAX_VALUE, Double.MIN_VALUE));

        System.out.println("Calc.cvtSat " + fb(1.5f) + " " + db(2.5) + " = " + Calc.cvtSat(1.5f, 2.5));
        System.out.println("Calc.cvtSat " + fb(Float.MAX_VALUE) + " " + db(-Double.MAX_VALUE) + " = "
            + Calc.cvtSat(Float.MAX_VALUE, -Double.MAX_VALUE));
        System.out.println("Calc.cvtSat " + fb(Float.NaN) + " " + db(Double.NaN) + " = " + Calc.cvtSat(Float.NaN, Double.NaN));
        // cvtSat takes (float, double), so the second argument needs double bits.
        System.out.println("Calc.cvtSat " + fb(-Float.MAX_VALUE) + " " + db((double) Float.MAX_VALUE) + " = "
            + Calc.cvtSat(-Float.MAX_VALUE, Float.MAX_VALUE));

        System.out.println("Calc.shifts 1 3 = " + Calc.shifts(1, 3));
        System.out.println("Calc.shifts -2147483648 31 = " + Calc.shifts(Integer.MIN_VALUE, 31));
        System.out.println("Calc.shifts 123456789 100 = " + Calc.shifts(123456789, 100));
        System.out.println("Calc.shifts -1 -1 = " + Calc.shifts(-1, -1));
        System.out.println("Calc.shifts 2147483647 0 = " + Calc.shifts(Integer.MAX_VALUE, 0));

        System.out.println("Flow.fib 20 = " + Flow.fib(20));
        System.out.println("Flow.fib 0 = " + Flow.fib(0));
        System.out.println("Flow.fib 1 = " + Flow.fib(1));

        System.out.println("Flow.sumsq 1000 = " + Flow.sumsq(1000));
        System.out.println("Flow.sumsq 0 = " + Flow.sumsq(0));
        System.out.println("Flow.sumsq -5 = " + Flow.sumsq(-5));

        System.out.println("Flow.sortHash " + ia(new int[] {5, 3, 8, 1, 9, 2, 2, 7}) + " = "
            + Flow.sortHash(new int[] {5, 3, 8, 1, 9, 2, 2, 7}));
        System.out.println("Flow.sortHash [] = " + Flow.sortHash(new int[0]));
        System.out.println("Flow.sortHash [1] = " + Flow.sortHash(new int[] {1}));
        System.out.println("Flow.sortHash [2147483647,-2147483648,0,-1] = "
            + Flow.sortHash(new int[] {Integer.MAX_VALUE, Integer.MIN_VALUE, 0, -1}));
        int[] arr = {5, 3, 8, 1, 9, 2, 2, 7};
        Flow.sortHash(arr);
        System.out.println("Flow.sortHash.mutated " + ia(arr) + " = " + arr.length);

        for (int k : new int[] {-1, 0, 1, 7, 13, 14, 15, 100}) {
            System.out.println("Flow.denseSwitch " + k + " = " + Flow.denseSwitch(k));
        }
        for (int k : new int[] {-1001, -1000, -43, -42, -2, -1, 0, 1, 2, 100, 999999, 1000000, 1000001}) {
            System.out.println("Flow.sparseSwitch " + k + " = " + Flow.sparseSwitch(k));
        }
        for (int k : new int[] {1, 2, 3, 4, 5, 0}) {
            System.out.println("Flow.fallthrough " + k + " = " + Flow.fallthrough(k));
        }
        System.out.println("Flow.labeled 5 = " + Flow.labeled(5));
        System.out.println("Flow.labeled -3 = " + Flow.labeled(-3));
        System.out.println("Flow.loops 5 = " + Flow.loops(5));
        System.out.println("Flow.loops 0 = " + Flow.loops(0));
        System.out.println("Flow.loops 1 = " + Flow.loops(1));
        System.out.println("Flow.loops 17 = " + Flow.loops(17));
        System.out.println("Flow.wideForms 9 = " + Flow.wideForms(9));
        System.out.println("Flow.wideForms -1 = " + Flow.wideForms(-1));
        System.out.println("Flow.wideLocals 2 = " + Flow.wideLocals(2));
        System.out.println("Flow.wideLocals -7 = " + Flow.wideLocals(-7));
        System.out.println("Flow.gotos 10 = " + Flow.gotos(10));
        System.out.println("Flow.gotos 0 = " + Flow.gotos(0));
        System.out.println("Flow.nullPaths null null = " + Flow.nullPaths(null, null));
        System.out.println("Flow.nullPaths obj " + ia(new int[] {4, 5}) + " = "
            + Flow.nullPaths("x", new int[] {4, 5}));

        System.out.println("Hier.virtualDispatch - = " + Hier.virtualDispatch());
        System.out.println("Hier.covariant - = " + Hier.covariant());
        System.out.println("Hier.ifaceDispatch - = " + Hier.ifaceDispatch());
        System.out.println("Hier.fields - = " + Hier.fields());
        System.out.println("Hier.typeChecks - = " + Hier.typeChecks());
        System.out.println("Hier.arrayStoreOk - = " + Hier.arrayStoreOk());
        faultRow("Hier.faultNullReceiver", Hier::faultNullReceiver);
        faultRow("Hier.faultBadCast", Hier::faultBadCast);
        faultRow("Hier.faultBadStore", Hier::faultBadStore);
        faultRow("Hier.faultOobRead", Hier::faultOobRead);
        faultRow("Hier.faultNegArray", Hier::faultNegArray);

        System.out.println("Hide.hideDefaults - = " + Hide.hideDefaults());
        System.out.println("Hide.hideThisSuper - = " + Hide.hideThisSuper());
        System.out.println("Hide.hideTwoLevel - = " + Hide.hideTwoLevel());
        System.out.println("Arr.mna - = " + Arr.mna());
        System.out.println("Arr.instanceofMatrix - = " + Arr.instanceofMatrix());
        System.out.println("Arr.castOk - = " + Arr.castOk());
        faultRow("Arr.faultCastPrimDimToRefDim", Arr::faultCastPrimDimToRefDim);
        faultRow("Arr.faultCastRefDimToPrimDim", Arr::faultCastRefDimToPrimDim);
        faultRow("Arr.faultCastPrimToArray", Arr::faultCastPrimToArray);

        System.out.println("SubA.aView - = " + SubA.aView());
        System.out.println("Super.superView - = " + Super.superView());
        System.out.println("SubB.bView - = " + SubB.bView());
        System.out.println("Super.superView - = " + Super.superView());

        System.out.println("NativeStub.addII 3 4 = " + NativeStub.addII(3, 4));
        System.out.println("NativeStub.addII 2147483647 1 = " + NativeStub.addII(Integer.MAX_VALUE, 1));
        System.out.println("NativeStub.addII -2147483648 -1 = " + NativeStub.addII(Integer.MIN_VALUE, -1));
        System.out.println("NativeStub.addFF " + fb(1.5f) + " " + fb(-2.25f) + " = " + fb(NativeStub.addFF(1.5f, -2.25f)));
        System.out.println("NativeStub.addFF " + fb(-0.0f) + " " + fb(0.0f) + " = " + fb(NativeStub.addFF(-0.0f, 0.0f)));
        System.out.println("NativeStub.addFF " + fb(Float.NaN) + " " + fb(1.0f) + " = "
            + fb(NativeStub.addFF(Float.NaN, 1.0f)));
        System.out.println("NativeStub.bitsToFloat 1078530011 = " + NativeStub.bitsToFloat(0x40490fdb));
        System.out.println("NativeStub.bitsToFloat -2147483648 = " + NativeStub.bitsToFloat(0x80000000));
        System.out.println("NativeStub.bitsToFloat 2147483647 = " + NativeStub.bitsToFloat(0x7fffffff));
        System.out.println("NativeStub.roundtripLongs 3 4 = " + NativeStub.roundtripLongs(3, 4));
        System.out.println("NativeStub.roundtripLongs -9223372036854775808 5 = "
            + NativeStub.roundtripLongs(Long.MIN_VALUE, 5));
        System.out.println("NativeStub.callAdd 3 4 = "
            + (NativeStub.addII(3, 4) + NativeStub.addII(4, 3)));
        System.out.println("NativeStub.callAdd 1000000000 1000000000 = "
            + (NativeStub.addII(1000000000, 1000000000) + NativeStub.addII(1000000000, 1000000000)));

        System.out.println("Try.basic - = " + Try.basic());
        System.out.println("Try.hierarchy 0 = " + Try.hierarchy(0));
        System.out.println("Try.hierarchy 1 = " + Try.hierarchy(1));
        System.out.println("Try.hierarchy 2 = " + Try.hierarchy(2));
        System.out.println("Try.nested 0 = " + Try.nested(0));
        System.out.println("Try.nested 1 = " + Try.nested(1));
        System.out.println("Try.nested 2 = " + Try.nested(2));
        System.out.println("Try.multiCatch 0 = " + Try.multiCatch(0));
        System.out.println("Try.multiCatch 1 = " + Try.multiCatch(1));
        faultRow("Try.multiCatchNoMatch", Try::multiCatchNoMatch);
        System.out.println("Try.finallyDup 0 = " + Try.finallyDup(0));
        System.out.println("Try.finallyDup 2 = " + Try.finallyDup(2));
        faultRow("Try.finallyDupThrow", Try::finallyDupThrow);
        faultRow("Try.finallyThrowNormal", Try::finallyThrowNormal);
        faultRow("Try.finallyThrowBody", Try::finallyThrowBody);
        System.out.println("Try.tryResource 0 = " + Try.tryResource(0));
        System.out.println("Try.tryResource 1 = " + Try.tryResource(1));
        System.out.println("Try.tryResource 2 = " + Try.tryResource(2));
        System.out.println("Try.chain 0 = " + Try.chain(0));
        System.out.println("Try.chain 1 = " + Try.chain(1));
        System.out.println("Try.rethrow - = " + Try.rethrow());
        System.out.println("Try.athrowNull 0 = " + Try.athrowNull(0));
        System.out.println("Try.athrowNull 1 = " + Try.athrowNull(1));
        System.out.println("Try.catchThrowable - = " + Try.catchThrowable());
        faultRow("Try.uncaught", Try::uncaught);
        System.out.println("Try.mirrorNativeThrow - = " + Try.mirrorNativeThrow());
        faultRow("Try.traceProbe", Try::traceProbe);

        System.out.println("Strings.lengthProbe - = " + Strings.lengthProbe());
        System.out.println("Strings.charProbe - = " + Strings.charProbe());
        System.out.println("Strings.substringProbe - = " + Strings.substringProbe());
        System.out.println("Strings.equalsProbe - = " + Strings.equalsProbe());
        System.out.println("Strings.identityProbe - = " + Strings.identityProbe());
        System.out.println("Strings.internProbe - = " + Strings.internProbe());
        System.out.println("Strings.hashProbe - = " + Strings.hashProbe());
        System.out.println("Strings.indexProbe - = " + Strings.indexProbe());
        System.out.println("Strings.searchProbe - = " + Strings.searchProbe());
        System.out.println("Strings.compareProbe - = " + Strings.compareProbe());
        System.out.println("Strings.caseProbe - = " + Strings.caseProbe());
        System.out.println("Strings.emptyProbe - = " + Strings.emptyProbe());
        System.out.println("Strings.valueOfProbe - = " + Strings.valueOfProbe());
        System.out.println("Strings.concatShapeProbe - = " + Strings.concatShapeProbe());
        System.out.println("Strings.sbChainProbe - = " + Strings.sbChainProbe());
        System.out.println("Strings.sbBufferProbe - = " + Strings.sbBufferProbe());
        System.out.println("Strings.charsProbe - = " + Strings.charsProbe());
        System.out.println("Strings.faultProbe - = " + Strings.faultProbe());
        System.out.println("Strings.sConcatChain = " + Strings.sConcatChain());
        System.out.println("Strings.sSubstring = " + Strings.sSubstring());
        System.out.println("Strings.sCase = " + Strings.sCase());
        System.out.println("Strings.sValueOfInt = " + Strings.sValueOfInt());
        System.out.println("Strings.sValueOfFloat = " + Strings.sValueOfFloat());
        System.out.println("Strings.sValueOfDouble = " + Strings.sValueOfDouble());
        System.out.println("Strings.sInterned = " + Strings.sInterned());
        System.out.println("Strings.sGrow = " + Strings.sGrow());
        System.out.println("Strings.concatProbe = " + Strings.concatProbe());
        System.out.println("Strings.charProbe2 = " + Strings.charProbe2());

        System.out.println("Bench.loop 100000 12345 = " + bench.Bench.loop(100000, 12345));

        System.out.println("Throwy.hierarchy - = " + Throwy.hierarchy());
        System.out.println("Throwy.messageShape - = " + Throwy.messageShape());
        System.out.println("Throwy.materializedArray - = " + Throwy.materializedArray());
        System.out.println("Throwy.materializedSubstring - = " + Throwy.materializedSubstring());
        System.out.println("Throwy.materializedCtor - = " + Throwy.materializedCtor());
        System.out.println("Throwy.materializedArith - = " + Throwy.materializedArith());
        System.out.println("Throwy.classIdentity - = " + Throwy.classIdentity());
        System.out.println("Throwy.className - = " + Throwy.className());
        System.out.println("Throwy.classFlags - = " + Throwy.classFlags());
        System.out.println("Throwy.forNameShape - = " + Throwy.forNameShape());
        System.out.println("Throwy.valueOfShape - = " + Throwy.valueOfShape());
        System.out.println("Throwy.caseMapped - = " + Throwy.caseMapped());
        System.out.println("Throwy.causeShape - = " + Throwy.causeShape());
        System.out.println("Throwy.initCauseRules - = " + Throwy.initCauseRules());

        System.out.println("Lang.cacheIdentity - = " + Lang.cacheIdentity());
        System.out.println("Lang.parseRoundTrip - = " + Lang.parseRoundTrip());
        System.out.println("Lang.charTables - = " + Lang.charTables());
        System.out.println("Lang.mathIntEdges - = " + Lang.mathIntEdges());
        System.out.println("Lang.mathRoundEdges - = " + Lang.mathRoundEdges());
        System.out.println("Lang.valueOfUnbox - = " + Lang.valueOfUnbox());
        System.out.println("Lang.arraycopyOverlap - = " + Lang.arraycopyOverlap());
        System.out.println("Lang.getPropertyProbe - = " + Lang.getPropertyProbe());
        System.out.println("Lang.ieeeRem - = " + db(Lang.ieeeRem()));
        System.out.println("Lang.hypot - = " + db(Lang.hypot()));
        System.out.println("Lang.sqrtEdge - = " + db(Lang.sqrtEdge()));
        System.out.println("Lang.exactArithFaults - = " + Lang.exactArithFaults());
        System.out.println("Lang.faultShapes - = " + Lang.faultShapes());

        System.out.println("Colls.alSurface - = " + Colls.alSurface());
        System.out.println("Colls.llSurface - = " + Colls.llSurface());
        System.out.println("Colls.vecSurface - = " + Colls.vecSurface());
        System.out.println("Colls.itrWalk - = " + Colls.itrWalk());
        System.out.println("Colls.cmeBits - = " + Colls.cmeBits());
        System.out.println("Colls.arraysSortBits - = " + Colls.arraysSortBits());
        System.out.println("Colls.sortStabilityBits - = " + Colls.sortStabilityBits());
        System.out.println("Colls.binarySearchBits - = " + Colls.binarySearchBits());
        System.out.println("Colls.arraysCopyFillBits - = " + Colls.arraysCopyFillBits());
        System.out.println("Colls.nestedShape - = " + Colls.nestedShape());
        System.out.println("Colls.typeChecks - = " + Colls.typeChecks());
        faultRow("Colls.faultGetOob", Colls::faultGetOob);
        faultRow("Colls.faultLlEmptyFirst", Colls::faultLlEmptyFirst);
        faultRow("Colls.faultCme", Colls::faultCme);
        faultRow("Colls.faultIseDoubleRemove", Colls::faultIseDoubleRemove);
        faultRow("Colls.faultCastToIterator", Colls::faultCastToIterator);
        faultRow("Colls.faultNegCapacity", Colls::faultNegCapacity);
        faultRow("Colls.faultItrExhausted", Colls::faultItrExhausted);

        System.out.println("Maps.hmOrder - = " + Maps.hmOrder());
        System.out.println("Maps.htOrder - = " + Maps.htOrder());
        System.out.println("Maps.mapBasics - = " + Maps.mapBasics());
        System.out.println("Maps.htBasics - = " + Maps.htBasics());
        System.out.println("Maps.equalsContracts - = " + Maps.equalsContracts());
        System.out.println("Maps.setSurface - = " + Maps.setSurface());
        System.out.println("Maps.entryOps - = " + Maps.entryOps());
        System.out.println("Maps.viewOps - = " + Maps.viewOps());
        System.out.println("Maps.collStatics - = " + Maps.collStatics());
        System.out.println("Maps.bits - = " + Maps.bits());
        System.out.println("Maps.dateBits - = " + Maps.dateBits());
        System.out.println("Maps.stkBits - = " + Maps.stkBits());
        System.out.println("Maps.propsBits - = " + Maps.propsBits());
        System.out.println("Maps.lattice - = " + Maps.lattice());
        System.out.println("Maps.dedupSort - = " + Maps.dedupSort());
        faultRow("Maps.faultHtNullKey", Maps::faultHtNullKey);
        faultRow("Maps.faultViewAdd", Maps::faultViewAdd);
        faultRow("Maps.faultMapCme", Maps::faultMapCme);
        faultRow("Maps.faultEnumExhausted", Maps::faultEnumExhausted);
        faultRow("Maps.faultStkExhausted", Maps::faultStkExhausted);

        System.out.println("Io.baiSurface - = " + Io.baiSurface());
        System.out.println("Io.baoSurface - = " + Io.baoSurface());
        System.out.println("Io.srSurface - = " + Io.srSurface());
        System.out.println("Io.dataSurface - = " + Io.dataSurface());
        System.out.println("Io.dataUtfBits - = " + Io.dataUtfBits());
        System.out.println("Io.bisSurface - = " + Io.bisSurface());
        System.out.println("Io.bisCompact - = " + Io.bisCompact());
        System.out.println("Io.bosSurface - = " + Io.bosSurface());
        System.out.println("Io.psSurface - = " + Io.psSurface());
        System.out.println("Io.pwSurface - = " + Io.pwSurface());
        System.out.println("Io.filterSurface - = " + Io.filterSurface());
        System.out.println("Io.fileSurface - = " + Io.fileSurface());
        System.out.println("Io.excSurface - = " + Io.excSurface());
        System.out.println("Io.serialMarker - = " + Io.serialMarker());
        faultRowEx("Io.faultDataEof", Io::faultDataEof);
        faultRowEx("Io.faultSrClosed", Io::faultSrClosed);
        faultRowEx("Io.faultUtfMalformed", Io::faultUtfMalformed);
        faultRowEx("Io.faultFisMissing", Io::faultFisMissing);

        // The path is absolute because JDK 27 ignores user.dir when it resolves files.
        java.io.File jarDir = new java.io.File("/tmp/bodyjar-jar-test");
        // A leftover file at any shared path would change the output, so delete them first.
        String[] sharedPaths = { Jar.JAR_PATH, Jar.MISSING_PATH, Jar.ROUNDTRIP_PATH };
        for (int i = 0; i < sharedPaths.length; i++) {
            try {
                java.nio.file.Files.deleteIfExists(
                    java.nio.file.Paths.get(sharedPaths[i]));
            } catch (java.io.IOException e) {
                throw new RuntimeException(
                    "jar fixture pre-scrub failed: " + sharedPaths[i], e);
            }
        }
        try {
            jarDir.mkdirs();
            byte[] jarBytes = java.nio.file.Files.readAllBytes(
                java.nio.file.Paths.get("jarbytes/00001.jar"));
            java.nio.file.Files.write(java.nio.file.Paths.get(Jar.JAR_PATH), jarBytes);
            System.out.println("Jar.jarSurface - = " + Jar.jarSurface());
            faultRowEx("Jar.faultJarMissing", Jar::faultJarMissing);
        } catch (java.io.IOException e) {
            throw new RuntimeException("jar fixture setup failed", e);
        } finally {
            java.io.File[] leftovers = jarDir.listFiles();
            if (leftovers != null) {
                for (java.io.File f : leftovers) {
                    f.delete();
                }
            }
            jarDir.delete();
        }
    }
}