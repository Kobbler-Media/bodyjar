package java.awt.event;

import java.awt.AWTEvent;

/** Runs code on the event thread. */
public class InvocationEvent extends AWTEvent {
    public static final int INVOCATION_FIRST = 1200;
    public static final int INVOCATION_DEFAULT = INVOCATION_FIRST;
    public static final int INVOCATION_LAST = INVOCATION_DEFAULT;

    protected Runnable runnable;
    protected Object notifier;
    protected boolean catchExceptions;

    private final long when = System.currentTimeMillis();
    private Throwable thrown;

    public InvocationEvent(Object source, Runnable runnable) {
        this(source, runnable, null, false);
    }

    public InvocationEvent(Object source, Runnable runnable, Object notifier, boolean catchThrowables) {
        this(source, INVOCATION_DEFAULT, runnable, notifier, catchThrowables);
    }

    protected InvocationEvent(Object source, int id, Runnable runnable, Object notifier, boolean catchThrowables) {
        super(source, id);
        this.runnable = runnable;
        this.notifier = notifier;
        this.catchExceptions = catchThrowables;
    }

    public void dispatch() {
        try {
            if (catchExceptions) {
                try {
                    runnable.run();
                } catch (Throwable t) {
                    thrown = t;
                }
            } else {
                runnable.run();
            }
        } finally {
            if (notifier != null) {
                synchronized (notifier) {
                    notifier.notifyAll();
                }
            }
        }
    }

    public Exception getException() {
        return thrown instanceof Exception ? (Exception) thrown : null;
    }

    public Throwable getThrowable() {
        return thrown;
    }

    public long getWhen() {
        return when;
    }

    public String paramString() {
        return (getID() == INVOCATION_DEFAULT ? "INVOCATION_DEFAULT" : "unknown type")
            + ",runnable=" + runnable + ",notifier=" + notifier + ",catchExceptions=" + catchExceptions
            + ",when=" + when;
    }
}
