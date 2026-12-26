package org.bodyjar;

/** A call into an application, which another thread may wait for. */
public abstract class Callback {
    private boolean finished;

    protected abstract void call();

    /** Makes the call. What it throws is printed, so that one bad listener does not stop the others. */
    public final void run() {
        try {
            call();
        } catch (Throwable t) {
            System.err.println("callback failed: " + t);
        }
        finish();
    }

    /** Lets go of who waits; on its own for a call that will not be made. */
    public final synchronized void finish() {
        finished = true;
        notifyAll();
    }

    public final synchronized void waitUntilFinished() throws InterruptedException {
        while (!finished) wait();
    }
}
