// Prints the JDK's exception messages for common faults.
public class Faults {
    static void row(String label, String v) {
        System.out.println("jdk/fault#" + label + " = " + v);
    }

    static String msg(Runnable r) {
        try {
            r.run();
            return "<no fault>";
        } catch (Throwable t) {
            return t.getClass().getSimpleName() + ": " + t.getMessage();
        }
    }

    public static void main(String[] args) {
        String s2 = "ab";

        row("charAt", msg(() -> s2.charAt(5)));
        row("charAtNeg", msg(() -> s2.charAt(-1)));
        row("charAtEmpty", msg(() -> "".charAt(0)));
        row("substring1Far", msg(() -> s2.substring(3)));
        row("substring1Neg", msg(() -> s2.substring(-1)));
        row("substringRev", msg(() -> s2.substring(2, 1)));
        row("substringNegBegin", msg(() -> s2.substring(-1, 2)));
        row("substringLongEnd", msg(() -> s2.substring(0, 3)));
        row("substringRevFar", msg(() -> s2.substring(5, 2)));
        row("substringBothBad", msg(() -> s2.substring(9, 1)));
        row("indexOfFromFar", String.valueOf(s2.indexOf('x', 9)));
        row("indexOfFromNeg", msg(() -> s2.indexOf('x', -1)));
        row("startsWithNegOff", msg(() -> s2.startsWith("a", -1)));
        row("startsWithOffFar", msg(() -> s2.startsWith("a", 5)));
        row("endsWithLonger", String.valueOf(s2.endsWith("abc")));
        row("startsWithEmptyOff", String.valueOf(s2.startsWith("", 2)));
        row("concatNull", msg(() -> s2.concat(null)));
        String nullStr = null;
        row("nullReceiver", msg(() -> nullStr.length()));

        row("divZero", msg(() -> { int z = 0; int q = 1 / z; System.out.print(q); }));
        row("remZero", msg(() -> { int z = 0; int q = 1 % z; System.out.print(q); }));
        row("divZeroLong", msg(() -> { long z = 0; long q = 1L / z; System.out.print(q); }));
        row("remMinModNeg1", msg(() -> { long q = Long.MIN_VALUE % -1L; if (q != 0) System.out.println("jdk/WARN " + q); }));
        row("divByZeroLit", msg(() -> { int q = 1 / 0; System.out.print(q); }));
        row("floatDivZero", String.valueOf(1.0f / 0.0f));
        row("floatZeroDivZero", String.valueOf(0.0f / 0.0f));
        row("doubleDivZero", String.valueOf(1.0 / 0.0));
        row("doubleModZero", String.valueOf(1.0 % 0.0));
        row("divMinNeg1", String.valueOf(Integer.MIN_VALUE / -1));

        row("aioobe", msg(() -> { int[] a = new int[5]; int x = a[7]; System.out.print(x); }));
        row("aioobeNeg", msg(() -> { int[] a = new int[5]; int x = a[-1]; System.out.print(x); }));
        row("aioobeEmpty", msg(() -> { int[] a = new int[0]; int x = a[0]; System.out.print(x); }));
        row("aastore", msg(() -> { Object[] a = new String[2]; a[0] = new Integer(1); }));

        row("negArray", msg(() -> { int[] a = new int[-3]; System.out.print(a); }));
        row("negArrayMin", msg(() -> { int[] a = new int[Integer.MIN_VALUE]; System.out.print(a); }));
        row("multianewNeg", msg(() -> { int[][] a = new int[2][-1]; System.out.print(a); }));

        row("cce", msg(() -> { Object o = "s"; Integer i = (Integer) o; System.out.print(i); }));
        row("cceArray", msg(() -> { Object a = new int[2]; String[] s = (String[]) a; System.out.print(s); }));

        row("stackOverflow", msg(() -> dive(100000)));
    }

    static int dive(int n) { return dive(n + 1); }
}