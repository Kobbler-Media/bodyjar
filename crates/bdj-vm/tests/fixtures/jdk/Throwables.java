// Prints the JDK's Throwable messages, causes and hierarchy.
public class Throwables {
    static void row(String label, Object v) {
        System.out.println("jdk/throwable#" + label + " = " + v);
    }

    public static void main(String[] args) {
        row("rtToStringMsg", new RuntimeException("boom").toString());
        row("rtToStringNoMsg", new RuntimeException().toString());
        row("rtGetMessage", new RuntimeException("boom").getMessage());
        row("rtGetMessageNull", String.valueOf(new RuntimeException().getMessage()));
        row("exToStringMsg", new Exception("e1").toString());
        row("aeToStringMsg", new ArithmeticException("/ by zero").toString());
        row("ioToStringMsg", new java.io.IOException("io").toString());
        row("subToString", new MyRt("m").toString());
        row("iooobeAbstract", java.lang.reflect.Modifier.isAbstract(
            IndexOutOfBoundsException.class.getModifiers()));
        row("vmErrorAbstract", java.lang.reflect.Modifier.isAbstract(
            VirtualMachineError.class.getModifiers()));
        row("iooobeSuper", IndexOutOfBoundsException.class.getSuperclass().getName());
        row("sioobeSuper", StringIndexOutOfBoundsException.class.getSuperclass().getName());
        row("aioobeSuper", ArrayIndexOutOfBoundsException.class.getSuperclass().getName());
        row("nfeSuper", NumberFormatException.class.getSuperclass().getName());
        row("iaeSuper", IllegalArgumentException.class.getSuperclass().getName());
        row("iseSuper", IllegalStateException.class.getSuperclass().getName());
        row("uoeSuper", UnsupportedOperationException.class.getSuperclass().getName());
        row("npeSuper", NullPointerException.class.getSuperclass().getName());
        row("ceSuper", ClassCastException.class.getSuperclass().getName());
        row("aeSuper", ArithmeticException.class.getSuperclass().getName());
        row("aseSuper", ArrayStoreException.class.getSuperclass().getName());
        row("naseSuper", NegativeArraySizeException.class.getSuperclass().getName());
        row("ieSuper", InterruptedException.class.getSuperclass().getName());
        row("seSuper", SecurityException.class.getSuperclass().getName());
        row("cnfeSuper", ClassNotFoundException.class.getSuperclass().getName());
        row("ioSuper", java.io.IOException.class.getSuperclass().getName());
        row("fnfeSuper", java.io.FileNotFoundException.class.getSuperclass().getName());
        row("iiiSuper", java.io.InterruptedIOException.class.getSuperclass().getName());
        row("errorSuper", Error.class.getSuperclass().getName());
        row("vmeSuper", VirtualMachineError.class.getSuperclass().getName());
        row("soeSuper", StackOverflowError.class.getSuperclass().getName());
        row("oomSuper", OutOfMemoryError.class.getSuperclass().getName());
        row("linkageSuper", LinkageError.class.getSuperclass().getName());
        row("rtSuper", RuntimeException.class.getSuperclass().getName());
        row("exSuper", Exception.class.getSuperclass().getName());
        row("throwableSuper", Throwable.class.getSuperclass().getName());
        row("throwableIface", Throwable.class.getInterfaces()[0].getName());
        row("catchRtAe", catchChain(() -> { throw new ArithmeticException("x"); }));
        row("catchExError", catchChain(() -> { throw new Error("e"); }));
        row("catchExAe", catchChain(() -> { throw new ArithmeticException("x"); }));
        row("catchIoEx", catchChain(() -> { throw new java.io.IOException("io"); }));
        Exception cause = new Exception("c");
        RuntimeException wrapped = new RuntimeException(cause);
        row("causeCtorGetMessage", wrapped.getMessage());
        row("causeCtorGetCause", wrapped.getCause() == cause);
        row("initCauseNoArg", initCauseProbe(new RuntimeException()));
        row("initCauseMsgCtor", initCauseProbe(new RuntimeException("m")));
        row("initCauseTwice", initCauseProbe2());
        row("initCauseSelf", initCauseSelf());
        row("nullMsgCtor", String.valueOf(new RuntimeException((String) null).getMessage()));
    }

    static String initCauseProbe(RuntimeException e) {
        try {
            e.initCause(new Exception("c"));
            return "ok:" + e.getCause().getMessage();
        } catch (Throwable t) {
            return t.getClass().getSimpleName() + ": " + t.getMessage();
        }
    }

    static String initCauseProbe2() {
        RuntimeException e = new RuntimeException();
        e.initCause(new Exception("c1"));
        try {
            e.initCause(new Exception("c2"));
            return "ok";
        } catch (Throwable t) {
            return t.getClass().getSimpleName() + ": " + t.getMessage();
        }
    }

    static String initCauseSelf() {
        RuntimeException e = new RuntimeException();
        try {
            e.initCause(e);
            return "ok";
        } catch (Throwable t) {
            return t.getClass().getSimpleName() + ": " + t.getMessage();
        }
    }

    static String catchChain(ThrowingRunnable r) {
        try {
            r.run();
            return "none";
        } catch (RuntimeException e) {
            return "RuntimeException";
        } catch (Exception e) {
            return "Exception";
        } catch (Throwable t) {
            return "Throwable";
        }
    }

    interface ThrowingRunnable { void run() throws Exception; }

    static class MyRt extends RuntimeException {
        MyRt(String m) { super(m); }
    }
}