package org.bodyjar;

import javax.tv.xlet.Xlet;
import org.dvb.application.AppStateChangeEventListener;
import org.dvb.application.DVBJProxy;

/**
 * Takes one xlet through its life. Whoever asks for a change only queues it; the runner's own
 * thread makes every call to the xlet, so an xlet that blocks holds up nobody else.
 */
public class XletRunner implements DVBJProxy, Runnable {
    /** The xlet threw where it had to change state; only the end of the application follows. */
    private static final int BROKEN = 8;

    private final Mailbox transitions = new Mailbox();
    private final AppContext context;
    private Thread thread;
    private Xlet xlet;
    private volatile int state = NOT_LOADED;
    private volatile Throwable failure;

    protected XletRunner(AppContext context) {
        this.context = context;
    }

    static XletRunner create(AppContext context, ThreadGroup application) {
        XletRunner runner = new XletRunner(context);
        runner.thread = new Thread(application, runner, "Xlet");
        runner.thread.setDaemon(true);
        runner.thread.start();
        return runner;
    }

    public int getState() {
        return state;
    }

    /** What the xlet threw last, as text, or null. */
    String failure() {
        Throwable thrown = failure;
        return thrown == null ? null : thrown.toString();
    }

    public void load() {
        advanceTo(LOADED, null);
    }

    public void init() {
        advanceTo(PAUSED, null);
    }

    public void start() {
        advanceTo(STARTED, null);
    }

    public void start(String[] arguments) {
        advanceTo(STARTED, arguments);
    }

    private void advanceTo(int goal, final String[] arguments) {
        ask(new Transition(goal) {
            boolean attempt() throws Throwable {
                return advance(goal, arguments);
            }
        });
    }

    public void resume() {
        ask(new Transition(STARTED) {
            boolean attempt() throws Throwable {
                return state == PAUSED && advance(STARTED, null);
            }
        });
    }

    public void pause() {
        ask(new Transition(PAUSED) {
            boolean attempt() throws Throwable {
                if (state != STARTED) return false;
                xlet.pauseXlet();
                state = PAUSED;
                return true;
            }
        });
    }

    public void stop(boolean force) {
        ask(new End(force));
    }

    /** Waits for the end too; one of the outcomes in {@link Transition}. */
    int stop(boolean force, long millis) throws InterruptedException {
        End end = new End(force);
        ask(end);
        return end.outcomeWithin(millis);
    }

    /** The xlet says that it has already paused. */
    void notifyPaused() {
        ask(new Transition(PAUSED) {
            boolean attempt() {
                state = PAUSED;
                return true;
            }
        });
    }

    /** The xlet says that it has already ended. */
    void notifyDestroyed() {
        ask(new Transition(DESTROYED) {
            boolean attempt() {
                state = DESTROYED;
                return true;
            }
        });
    }

    /** Takes no more requests; the thread ends after those it has. */
    void close() {
        transitions.close();
    }

    private void ask(Transition transition) {
        if (!transitions.put(transition)) transition.settle(false);
    }

    private final class End extends Transition {
        private final boolean force;

        End(boolean force) {
            super(DESTROYED);
            this.force = force;
        }

        boolean attempt() throws Throwable {
            if (state == BROKEN) return false;
            if (state == PAUSED || state == STARTED) xlet.destroyXlet(force);
            xlet = null;
            state = DESTROYED;
            return true;
        }
    }

    /** Goes through every state between the present one and the goal. */
    private boolean advance(int goal, String[] arguments) throws Throwable {
        int before = state;
        if (state == NOT_LOADED) {
            xlet = context.newXlet();
            state = LOADED;
        }
        if (state == LOADED && goal != LOADED) {
            xlet.initXlet(context);
            state = PAUSED;
        }
        if (state == PAUSED && goal == STARTED) {
            if (arguments != null) context.setArguments(arguments);
            xlet.startXlet();
            state = STARTED;
        }
        return state == goal && state != before;
    }

    public void run() {
        Object next;
        while ((next = transitions.next()) != null) {
            Transition transition = (Transition) next;
            int before = state;
            boolean reached = false;
            try {
                reached = transition.attempt();
            } catch (Throwable t) {
                failure = t;
                state = BROKEN;
            }
            announce(before, transition.goal, reached);
            // An application that has ended can be loaded again.
            if (state == DESTROYED) state = NOT_LOADED;
            transition.settle(reached);
        }
    }

    /** Tells the listeners. */
    private native void announce(int before, int goal, boolean reached);

    public native void addAppStateChangeEventListener(AppStateChangeEventListener listener);

    public native void removeAppStateChangeEventListener(AppStateChangeEventListener listener);
}
