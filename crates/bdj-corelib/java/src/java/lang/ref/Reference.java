package java.lang.ref;

/**
 * Holds its referent's handle as a number, which the collector does not follow. A handle can come to name another
 * object once its own is gone, so the identity hash is checked too.
 */
public abstract class Reference {
    private int handle;
    private int identity;
    /** Where this waits to be enqueued, or has been; null once dequeued. */
    ReferenceQueue queue;
    boolean enqueued;
    Reference before;
    Reference after;

    Reference(Object referent, ReferenceQueue queue) {
        handle = handleOf(referent);
        identity = System.identityHashCode(referent);
        if (queue != null) {
            queue.watch(this);
        }
    }

    static native int handleOf(Object o);

    /** The object, or null if it has been collected. */
    static native Object resolve(int handle, int identity);

    public Object get() {
        return resolve(handle, identity);
    }

    boolean collected() {
        return handle != 0 && resolve(handle, identity) == null;
    }

    public void clear() {
        handle = 0;
    }

    public boolean isEnqueued() {
        ReferenceQueue q = queue;
        return q != null && q.holds(this);
    }

    public boolean enqueue() {
        ReferenceQueue q = queue;
        return q != null && q.enqueue(this);
    }
}
