package fix;

public class Threads {
    static String priorities() {
        Thread t = new Thread("named");
        String before = Fix.of(t.getPriority(), Thread.MIN_PRIORITY, Thread.NORM_PRIORITY, Thread.MAX_PRIORITY);
        t.setPriority(7);
        return Fix.of(before, t.getPriority(), t.getName(), t.isDaemon(), t.isAlive(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                t.setPriority(11);
                return null;
            }
        }));
    }

    /** Records its thread's name, or throws an exception carrying it. */
    private static class Work implements Runnable {
        private final StringBuffer seen;

        Work(StringBuffer seen) {
            this.seen = seen;
        }

        public void run() {
            String name = Thread.currentThread().getName();
            if (seen == null) {
                throw new IllegalStateException("from " + name);
            }
            seen.append(name);
        }
    }

    private static class Recorder implements Thread.UncaughtExceptionHandler {
        private final StringBuffer seen;
        private final String label;

        Recorder(StringBuffer seen, String label) {
            this.seen = seen;
            this.label = label;
        }

        public void uncaughtException(Thread t, Throwable e) {
            seen.append(label).append(' ').append(t.getName()).append(' ').append(e.getClass().getName()).append(';');
        }
    }

    static String lifecycle() throws Exception {
        StringBuffer seen = new StringBuffer();
        Thread t = new Thread(new Work(seen), "worker");
        t.setDaemon(true);
        Thread.yield();
        t.start();
        t.join(5000, 0);
        Thread.sleep(1, 1);
        Thread grouped = new Thread(new ThreadGroup("g"), new Work(seen));
        return Fix.of(seen, t.isAlive(), t.isDaemon(), grouped.getThreadGroup().getName());
    }

    static String unhandled() throws Exception {
        Thread t = new Thread(new Work(null), "loner");
        t.start();
        t.join();
        return Fix.of(t.isAlive());
    }

    static String handlers() throws Exception {
        StringBuffer seen = new StringBuffer();
        Thread own = new Thread(new Work(null), "first");
        Recorder mine = new Recorder(seen, "own");
        own.setUncaughtExceptionHandler(mine);
        own.start();
        own.join();
        Thread.setDefaultUncaughtExceptionHandler(new Recorder(seen, "default"));
        Thread other = new Thread(new Work(null), "second");
        boolean group = other.getUncaughtExceptionHandler() == other.getThreadGroup();
        other.start();
        other.join();
        return Fix.of(new Thread().getUncaughtExceptionHandler() != mine, group, seen);
    }
}
