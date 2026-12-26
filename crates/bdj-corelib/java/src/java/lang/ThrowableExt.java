package java.lang;

import java.io.PrintStream;
import java.io.PrintWriter;

/** The Throwable members that need no native support; the class delegates to these. */
final class ThrowableExt {
    private ThrowableExt() {}

    static String getLocalizedMessage(Throwable self) {
        return self.getMessage();
    }

    static String toString(Throwable self) {
        String name = self.getClass().getName();
        String message = self.getLocalizedMessage();
        return message == null ? name : name + ": " + message;
    }

    /** The interpreter's frames are not exposed to Java, so a trace has only the lines it was given. */
    static StackTraceElement[] getStackTrace(Throwable self) {
        return self.trace == null ? new StackTraceElement[0] : copy(self.trace);
    }

    static void setStackTrace(Throwable self, StackTraceElement[] trace) {
        for (int i = 0; i < trace.length; i++) {
            if (trace[i] == null) {
                throw new NullPointerException("stackTrace[" + i + "]");
            }
        }
        self.trace = copy(trace);
    }

    private static StackTraceElement[] copy(StackTraceElement[] trace) {
        StackTraceElement[] out = new StackTraceElement[trace.length];
        System.arraycopy(trace, 0, out, 0, trace.length);
        return out;
    }

    static Throwable fillInStackTrace(Throwable self) {
        return self;
    }

    static void printStackTrace(Throwable self, PrintStream s) {
        synchronized (s) {
            s.print(lines(self));
        }
    }

    static void printStackTrace(Throwable self, PrintWriter s) {
        synchronized (s) {
            s.print(lines(self));
        }
    }

    private static String lines(Throwable self) {
        StringBuffer out = new StringBuffer();
        String prefix = "";
        for (Throwable t = self; t != null; t = t.getCause()) {
            out.append(prefix).append(t).append('\n');
            StackTraceElement[] trace = t.getStackTrace();
            for (int i = 0; i < trace.length; i++) {
                out.append("\tat ").append(trace[i]).append('\n');
            }
            prefix = "Caused by: ";
        }
        return out.toString();
    }
}
