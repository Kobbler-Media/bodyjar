package org.bodyjar;

/** Makes one application's calls, one after the other, on a thread of the application. */
public final class CallbackQueue implements Runnable {
    private static final long LAST_CALLS_MS = 5000;

    private final Mailbox mailbox = new Mailbox();
    private final Thread thread;

    private CallbackQueue(ThreadGroup application, String name) {
        thread = new Thread(application, this, name);
        thread.setDaemon(true);
    }

    static CallbackQueue create(ThreadGroup application, String name) {
        CallbackQueue queue = new CallbackQueue(application, name);
        queue.thread.start();
        return queue;
    }

    public void put(Callback callback) {
        if (!mailbox.put(callback)) callback.finish();
    }

    public void run() {
        Object callback;
        while ((callback = mailbox.next()) != null) ((Callback) callback).run();
    }

    /** Takes no more calls; the thread ends after those it has. */
    void close() {
        mailbox.close();
    }

    /** Closes the queue and gives the calls it has some time to finish. */
    void shutdown() throws InterruptedException {
        close();
        thread.join(LAST_CALLS_MS);
    }
}
