package java.lang;

import java.lang.ref.WeakReference;
import java.util.ArrayList;

public class ThreadGroup implements Thread$UncaughtExceptionHandler {
    private static final ThreadGroup SYSTEM = new ThreadGroup();
    private static final ThreadGroup MAIN = new ThreadGroup(SYSTEM, "main");

    // The machine reads name and parent.
    private final String name;
    private final ThreadGroup parent;
    private int maxPriority;
    private boolean daemon;
    private boolean destroyed;
    /** Weak, since an application's groups are not told when it ends. */
    private final ArrayList children = new ArrayList();

    private ThreadGroup() {
        name = "system";
        parent = null;
        maxPriority = Thread.MAX_PRIORITY;
    }

    public ThreadGroup(String name) {
        this(ThreadExt.getThreadGroup(Thread.currentThread()), name);
    }

    public ThreadGroup(ThreadGroup parent, String name) {
        if (parent.destroyed) {
            throw new IllegalThreadStateException();
        }
        this.name = name;
        this.parent = parent;
        maxPriority = parent.maxPriority;
        daemon = parent.daemon;
        synchronized (parent.children) {
            parent.children();
            parent.children.add(new WeakReference(this));
        }
    }

    /** The group of a thread the machine only knows by its group's name. */
    static synchronized ThreadGroup named(String name) {
        if (name.equals(MAIN.name)) {
            return MAIN;
        }
        ThreadGroup[] known = MAIN.children();
        for (int i = known.length - 1; i >= 0; i--) {
            if (name.equals(known[i].name)) {
                return known[i];
            }
        }
        return new ThreadGroup(MAIN, name);
    }

    /** The children still alive; forgets the others. */
    private ThreadGroup[] children() {
        synchronized (children) {
            ArrayList live = new ArrayList();
            for (int i = children.size() - 1; i >= 0; i--) {
                Object child = ((WeakReference) children.get(i)).get();
                if (child == null) {
                    children.remove(i);
                } else {
                    live.add(0, child);
                }
            }
            return (ThreadGroup[]) live.toArray(new ThreadGroup[live.size()]);
        }
    }

    private Thread[] threads(boolean recurse) {
        Thread[] all = ThreadExt.started();
        ArrayList mine = new ArrayList();
        for (int i = 0; i < all.length; i++) {
            ThreadGroup g = ThreadExt.getThreadGroup(all[i]);
            if (g != null && (g == this || recurse && parentOf(g))) {
                mine.add(all[i]);
            }
        }
        return (Thread[]) mine.toArray(new Thread[mine.size()]);
    }

    private void addGroups(ArrayList to, boolean recurse) {
        ThreadGroup[] own = children();
        for (int i = 0; i < own.length; i++) {
            to.add(own[i]);
            if (recurse) {
                own[i].addGroups(to, true);
            }
        }
    }

    public final String getName() {
        return name;
    }

    public final ThreadGroup getParent() {
        return parent;
    }

    public final int getMaxPriority() {
        return maxPriority;
    }

    public final void setMaxPriority(int pri) {
        if (pri < Thread.MIN_PRIORITY || pri > Thread.MAX_PRIORITY) {
            return;
        }
        maxPriority = parent == null ? pri : Math.min(pri, parent.maxPriority);
        ThreadGroup[] own = children();
        for (int i = 0; i < own.length; i++) {
            own[i].setMaxPriority(pri);
        }
    }

    public final boolean isDaemon() {
        return daemon;
    }

    public final void setDaemon(boolean daemon) {
        this.daemon = daemon;
    }

    public synchronized boolean isDestroyed() {
        return destroyed;
    }

    public final void destroy() {
        if (destroyed || threads(true).length > 0) {
            throw new IllegalThreadStateException();
        }
        ThreadGroup[] own = children();
        for (int i = 0; i < own.length; i++) {
            own[i].destroy();
        }
        if (parent != null) {
            destroyed = true;
            parent.forget(this);
        }
    }

    private void forget(ThreadGroup child) {
        synchronized (children) {
            for (int i = children.size() - 1; i >= 0; i--) {
                if (((WeakReference) children.get(i)).get() == child) {
                    children.remove(i);
                }
            }
        }
    }

    public final boolean parentOf(ThreadGroup g) {
        while (g != null && g != this) {
            g = g.parent;
        }
        return g == this;
    }

    public final void checkAccess() {}

    public int activeCount() {
        return threads(true).length;
    }

    public int activeGroupCount() {
        ArrayList all = new ArrayList();
        addGroups(all, true);
        return all.size();
    }

    private static int copy(Object[] from, Object[] to) {
        int n = Math.min(from.length, to.length);
        System.arraycopy(from, 0, to, 0, n);
        return n;
    }

    public int enumerate(Thread[] list) {
        return enumerate(list, true);
    }

    public int enumerate(Thread[] list, boolean recurse) {
        return copy(threads(recurse), list);
    }

    public int enumerate(ThreadGroup[] list) {
        return enumerate(list, true);
    }

    public int enumerate(ThreadGroup[] list, boolean recurse) {
        ArrayList all = new ArrayList();
        addGroups(all, recurse);
        return copy(all.toArray(), list);
    }

    public final void interrupt() {
        Thread[] all = threads(true);
        for (int i = 0; i < all.length; i++) {
            all[i].interrupt();
        }
    }

    /** As far as a thread can be stopped here: see {@link Thread#stop()}. */
    public final void stop() {
        interrupt();
    }

    public final void suspend() {}

    public final void resume() {}

    public boolean allowThreadSuspension(boolean b) {
        return true;
    }

    public void uncaughtException(Thread t, Throwable e) {
        if (parent != null) {
            parent.uncaughtException(t, e);
        } else {
            ThreadExt.groupFallback(t, e);
        }
    }

    public void list() {
        list("");
    }

    private void list(String indent) {
        System.out.println(indent + this);
        Thread[] own = threads(false);
        for (int i = 0; i < own.length; i++) {
            System.out.println(indent + "    " + own[i]);
        }
        ThreadGroup[] groups = children();
        for (int i = 0; i < groups.length; i++) {
            groups[i].list(indent + "    ");
        }
    }

    public String toString() {
        return getClass().getName() + "[name=" + name + ",maxpri=" + maxPriority + "]";
    }
}
