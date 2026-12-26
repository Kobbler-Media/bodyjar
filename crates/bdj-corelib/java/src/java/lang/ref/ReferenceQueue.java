package java.lang.ref;

/** Finds collected referents when it is asked, but only looks if the collector has run since. */
public class ReferenceQueue {
    private static final long POLL_MILLIS = 50;

    private Reference watched;
    private Reference first;
    private Reference last;
    /** An object nothing refers to: once it is gone, a collection has happened. */
    private int canary;
    private int canaryIdentity;

    public ReferenceQueue() {
        renewCanary();
    }

    private void renewCanary() {
        Object o = new Object();
        canaryIdentity = System.identityHashCode(o);
        canary = Reference.handleOf(o);
    }

    synchronized void watch(Reference r) {
        r.queue = this;
        r.after = watched;
        if (watched != null) {
            watched.before = r;
        }
        watched = r;
    }

    private void unwatch(Reference r) {
        if (r.before == null) {
            watched = r.after;
        } else {
            r.before.after = r.after;
        }
        if (r.after != null) {
            r.after.before = r.before;
        }
        r.before = r.after = null;
    }

    synchronized boolean enqueue(Reference r) {
        if (r.queue != this || r.enqueued) {
            return false;
        }
        unwatch(r);
        r.enqueued = true;
        if (last == null) {
            first = r;
        } else {
            last.after = r;
        }
        last = r;
        notifyAll();
        return true;
    }

    synchronized boolean holds(Reference r) {
        sweep();
        return r.queue == this && r.enqueued;
    }

    private void sweep() {
        if (Reference.resolve(canary, canaryIdentity) != null) {
            return;
        }
        renewCanary();
        for (Reference r = watched; r != null;) {
            Reference next = r.after;
            if (r.collected()) {
                r.clear();
                enqueue(r);
            }
            r = next;
        }
    }

    public synchronized Reference poll() {
        sweep();
        Reference r = first;
        if (r != null) {
            first = r.after;
            if (first == null) {
                last = null;
            }
            r.after = null;
            r.queue = null;
        }
        return r;
    }

    public Reference remove() throws InterruptedException {
        return remove(0);
    }

    public synchronized Reference remove(long timeout) throws InterruptedException {
        if (timeout < 0) {
            throw new IllegalArgumentException("Negative timeout value");
        }
        long end = System.currentTimeMillis() + timeout;
        while (true) {
            Reference r = poll();
            long left = timeout == 0 ? POLL_MILLIS : end - System.currentTimeMillis();
            if (r != null || left <= 0) {
                return r;
            }
            wait(Math.min(left, POLL_MILLIS));
        }
    }
}
