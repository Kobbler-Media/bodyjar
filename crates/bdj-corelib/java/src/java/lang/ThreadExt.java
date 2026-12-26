package java.lang;

/** The Thread members that need no native support; the class delegates to these. */
final class ThreadExt {
    private ThreadExt() {}

    private static Thread$UncaughtExceptionHandler defaultHandler;

    static int getPriority(Thread self) {
        return self.priority == 0 ? Thread.NORM_PRIORITY : self.priority;
    }

    /** Recorded only: every Java thread is a host thread at the host's own priority. */
    static void setPriority(Thread self, int newPriority) {
        if (newPriority < Thread.MIN_PRIORITY || newPriority > Thread.MAX_PRIORITY) {
            throw new IllegalArgumentException();
        }
        ThreadGroup group = getThreadGroup(self);
        self.priority = group == null ? newPriority : Math.min(newPriority, group.getMaxPriority());
    }

    static boolean isAlive(Thread self) {
        String state = self.getState();
        return !state.equals("NEW") && !state.equals("TERMINATED");
    }

    static native String groupName(Thread self);

    static ThreadGroup getThreadGroup(Thread self) {
        if (self.getState().equals("TERMINATED")) {
            return null;
        }
        if (self.group == null) {
            self.group = ThreadGroup.named(groupName(self));
        }
        return self.group;
    }

    /** Every constructor ends here: gives the new thread what it takes from the one creating it. */
    static void adopt(Thread child) {
        Thread creator = Thread.currentThread();
        if (child.group == null) {
            child.group = getThreadGroup(creator);
        }
        child.priority = Math.min(getPriority(creator), child.group.getMaxPriority());
        InheritableThreadLocal.inherit(creator, child);
    }

    /** Every started thread that has not ended. */
    static native Thread[] started();

    static int enumerate(Thread[] tarray) {
        return getThreadGroup(Thread.currentThread()).enumerate(tarray);
    }

    static void checkAccess(Thread self) {}

    /** The machine cannot end another thread, so it is only asked to: anything it blocks in throws. */
    static void stop(Thread self) {
        self.interrupt();
    }

    static void stop(Thread self, Throwable reason) {
        if (reason == null) {
            throw new NullPointerException();
        }
        self.interrupt();
    }

    static void suspend(Thread self) {}

    static void resume(Thread self) {}

    static int countStackFrames(Thread self) {
        return 0;
    }

    static void destroy(Thread self) {
        throw new NoSuchMethodError();
    }

    static ClassLoader getContextClassLoader(Thread self) {
        return self.loader != null ? self.loader : ClassLoader.getSystemClassLoader();
    }

    static void setContextClassLoader(Thread self, ClassLoader loader) {
        self.loader = loader;
    }

    static int activeCount() {
        return Thread.currentThread().getThreadGroup().activeCount();
    }

    private static long roundedMillis(long millis, int nanos) {
        if (millis < 0) {
            throw new IllegalArgumentException("timeout value is negative");
        }
        if (nanos < 0 || nanos > 999999) {
            throw new IllegalArgumentException("nanosecond timeout value out of range");
        }
        return nanos >= 500000 || nanos != 0 && millis == 0 ? millis + 1 : millis;
    }

    static void sleep(long millis, int nanos) throws InterruptedException {
        Thread.sleep(roundedMillis(millis, nanos));
    }

    static void join(Thread self, long millis, int nanos) throws InterruptedException {
        self.join(roundedMillis(millis, nanos));
    }

    static String toString(Thread self) {
        ThreadGroup group = self.getThreadGroup();
        return "Thread[" + self.getName() + "," + self.getPriority() + "," + (group == null ? "" : group.getName())
                + "]";
    }

    static void dumpStack() {
        new Exception("Stack trace").printStackTrace(System.err);
    }

    static Thread$UncaughtExceptionHandler getUncaughtExceptionHandler(Thread self) {
        return self.handler != null ? self.handler : getThreadGroup(self);
    }

    static void setUncaughtExceptionHandler(Thread self, Thread$UncaughtExceptionHandler h) {
        self.handler = h;
    }

    static Thread$UncaughtExceptionHandler getDefaultUncaughtExceptionHandler() {
        return defaultHandler;
    }

    static void setDefaultUncaughtExceptionHandler(Thread$UncaughtExceptionHandler h) {
        defaultHandler = h;
    }

    /** Where the machine reports every exception a thread's run() let out. */
    static void dispatch(Thread t, Throwable e) {
        Thread$UncaughtExceptionHandler h = t == null ? defaultHandler : t.handler;
        if (h == null && t != null) {
            h = t.group;
        }
        if (h != null) {
            h.uncaughtException(t, e);
        } else {
            groupFallback(t, e);
        }
    }

    static void groupFallback(Thread t, Throwable e) {
        if (defaultHandler != null) {
            defaultHandler.uncaughtException(t, e);
        } else {
            System.err.print("Exception in thread \"" + (t == null ? "main" : t.getName()) + "\" ");
            e.printStackTrace(System.err);
        }
    }
}
