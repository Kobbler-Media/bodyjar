// Prints the exception text of the String(char[], offset, count) constructor.
public class Ctor {
    static void row(String label, Object v) {
        System.out.println("jdk/ctor#" + label + " = " + v);
    }

    public static void main(String[] args) {
        try {
            new String(new char[] { 'a', 'b' }, 1, 5);
            row("charRangeBad", "<no fault>");
        } catch (Throwable t) {
            row("charRangeBad", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        try {
            new String(new char[] { 'a', 'b' }, -1, 2);
            row("charRangeNeg", "<no fault>");
        } catch (Throwable t) {
            row("charRangeNeg", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        try {
            new String(new char[] { 'a', 'b' }, 0, -1);
            row("charCountNeg", "<no fault>");
        } catch (Throwable t) {
            row("charCountNeg", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        try {
            new String(new char[] { 'a', 'b' }, Integer.MAX_VALUE - 1, 5);
            row("charRangeOverflow", "<no fault>");
        } catch (Throwable t) {
            row("charRangeOverflow", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        row("charAtEnd", new String(new char[] { 'a', 'b' }, 2, 0));
        row("charFull", new String(new char[] { 'a', 'b' }, 0, 2));
    }
}