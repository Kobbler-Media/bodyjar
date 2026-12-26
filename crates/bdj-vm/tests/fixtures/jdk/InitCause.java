// Prints the JDK's initCause rules.
public class InitCause {
    static void row(String label, Object v) {
        System.out.println("jdk/initcause#" + label + " = " + v);
    }

    public static void main(String[] args) {
        RuntimeException e = new RuntimeException();
        Throwable r = e.initCause(null);
        row("nullUnsetRetSelf", r == e);
        row("nullUnsetCause", String.valueOf(e.getCause()));
        RuntimeException e2 = new RuntimeException();
        e2.initCause(new RuntimeException("x"));
        try {
            e2.initCause(null);
            row("nullAfterSet", "ok");
        } catch (Throwable t) {
            row("nullAfterSet", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        try {
            RuntimeException e3 = new RuntimeException("m", (Throwable) null);
            e3.initCause(new RuntimeException("x"));
            row("nullCauseCtorThenSet", "ok");
        } catch (Throwable t) {
            row("nullCauseCtorThenSet", t.getClass().getSimpleName() + ": " + t.getMessage());
        }
        row("nullCauseCtorMsg", String.valueOf(new RuntimeException((Throwable) null).getMessage()));
        java.io.StringWriter sw = new java.io.StringWriter();
        new IllegalStateException("boom").printStackTrace(new java.io.PrintWriter(sw));
        row("pstFirstLine", sw.toString().split("\n")[0]);
    }
}