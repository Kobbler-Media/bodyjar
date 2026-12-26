// Prints the JDK's faults for String ranges near Integer.MAX_VALUE, and initCause on caught
// exceptions.
public class Overflow {
    static void row(String label, Object v) {
        System.out.println("jdk/overflow#" + label + " = " + v);
    }

    static void matRow(String label, Object v) {
        System.out.println("jdk/mat#" + label + " = " + v);
    }

    public static void main(String[] args) {
        try {
            new String(new char[] { 'a', 'b' }, Integer.MAX_VALUE, Integer.MAX_VALUE);
            row("ctorBothMax", "<no fault>");
        } catch (Throwable t) {
            row("ctorBothMax", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        try {
            new String(new char[] { 'a', 'b' }, Integer.MAX_VALUE - 1, Integer.MAX_VALUE);
            row("ctorOffsetNearMax", "<no fault>");
        } catch (Throwable t) {
            row("ctorOffsetNearMax", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        try {
            "ab".substring(2147483646, 2147483647);
            row("substringOverEnd", "<no fault>");
        } catch (Throwable t) {
            row("substringOverEnd", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        try {
            "ab".substring(Integer.MAX_VALUE, Integer.MAX_VALUE);
            row("substringBothMax", "<no fault>");
        } catch (Throwable t) {
            row("substringBothMax", t.getClass().getSimpleName() + ": " + t.getMessage());
        }

        try {
            String s = null;
            s.length();
            matRow("npeNoFault", "<no fault>");
        } catch (NullPointerException t) {
            matRow("npeGetCauseUnset", String.valueOf(t.getCause()));
            t.initCause(new RuntimeException("x"));
            matRow("npeInitCause", t.getCause().toString());
        }
        try {
            throw new NullPointerException("z");
        } catch (NullPointerException t) {
            t.initCause(null);
            matRow("npeInitCauseNullOk", String.valueOf(t.getCause()));
            try {
                t.initCause(null);
                matRow("npeInitCauseTwice", "<no fault>");
            } catch (IllegalStateException e) {
                matRow("npeInitCauseTwice", e.getMessage());
            }
        }
    }
}