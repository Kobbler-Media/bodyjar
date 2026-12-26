package java.awt;

import java.awt.event.*;
import java.lang.reflect.InvocationTargetException;
import java.util.EmptyStackException;
import org.bodyjar.Callback;
import org.bodyjar.Mailbox;

/** Hands events to an application's components, one after the other. A queue may be pushed over another. */
public class EventQueue {
    /** What the toolkit's listeners of the application are; only its first queue uses this. */
    EventWatchers watchers;

    private EventQueue above;
    private EventQueue below;
    private AWTEvent current;
    private long latest;

    public EventQueue() {}

    /** The first queue of the calling application. */
    static EventQueue system() {
        EventQueue queue = Host.eventQueue();
        if (queue != null) return queue;
        synchronized (Host.class) {
            if (Host.eventQueue() == null) Host.setEventQueue(new EventQueue());
            return Host.eventQueue();
        }
    }

    private EventQueue top() {
        EventQueue q = this;
        while (q.above != null) q = q.above;
        return q;
    }

    /** Called on the event thread with each event taken from the application's list. */
    static void deliver(AWTEvent e) {
        EventQueue queue = system();
        AWTEvent outer = queue.current;
        queue.current = e;
        if (e instanceof InputEvent) queue.latest = ((InputEvent) e).getWhen();
        else if (e instanceof ActionEvent) queue.latest = ((ActionEvent) e).getWhen();
        else if (e instanceof InvocationEvent) queue.latest = ((InvocationEvent) e).getWhen();
        try {
            queue.top().dispatchEvent(e);
        } finally {
            queue.current = outer;
        }
    }

    public void postEvent(AWTEvent e) {
        if (e == null) throw new NullPointerException();
        if (above != null) above.postEvent(e);
        else Host.post(e);
    }

    protected void dispatchEvent(AWTEvent e) {
        if (e instanceof InvocationEvent) ((InvocationEvent) e).dispatch();
        else if (e.getSource() instanceof Component) ((Component) e.getSource()).dispatchEvent(e);
        else System.err.println("unable to dispatch event: " + e);
    }

    public synchronized void push(EventQueue queue) {
        EventQueue top = top();
        queue.below = top;
        top.above = queue;
    }

    protected void pop() {
        EventQueue top = top();
        if (top.below == null) throw new EmptyStackException();
        top.below.above = null;
        top.below = null;
    }

    public AWTEvent getNextEvent() throws InterruptedException {
        Mailbox mailbox = Host.mailbox();
        if (mailbox == null) throw new InterruptedException("the application has no event thread");
        while (true) {
            Callback next = (Callback) mailbox.take();
            if (next == null) throw new InterruptedException("the application is ending");
            AWTEvent e = Host.eventOf(next);
            if (e != null) {
                next.finish();
                return e;
            }
            next.run();
        }
    }

    public AWTEvent peekEvent() {
        return peek(-1);
    }

    public AWTEvent peekEvent(int id) {
        return peek(id);
    }

    private static AWTEvent peek(int id) {
        Mailbox mailbox = Host.mailbox();
        Object[] waiting = mailbox == null ? new Object[0] : mailbox.waiting();
        for (int i = 0; i < waiting.length; i++) {
            AWTEvent e = Host.eventOf(waiting[i]);
            if (e != null && (id < 0 || e.getID() == id)) return e;
        }
        return null;
    }

    public static AWTEvent getCurrentEvent() {
        return isDispatchThread() ? system().current : null;
    }

    public static long getMostRecentEventTime() {
        return isDispatchThread() ? system().latest : System.currentTimeMillis();
    }

    public static boolean isDispatchThread() {
        return Host.onEventThread();
    }

    public static void invokeLater(Runnable runnable) {
        system().postEvent(new InvocationEvent(Toolkit.getDefaultToolkit(), runnable));
    }

    public static void invokeAndWait(Runnable runnable) throws InterruptedException, InvocationTargetException {
        if (isDispatchThread()) throw new Error("Cannot call invokeAndWait from the event dispatcher thread");
        InvocationEvent e = new InvocationEvent(Toolkit.getDefaultToolkit(), runnable, null, true);
        Callback callback = Host.post(e);
        // One that is dropped because the application ends counts as finished.
        if (callback != null) callback.waitUntilFinished();
        if (e.getThrowable() != null) throw new InvocationTargetException(e.getThrowable());
    }
}
