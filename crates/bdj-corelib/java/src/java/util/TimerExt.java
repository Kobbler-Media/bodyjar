package java.util;

/** The Timer members that need no native support; the class delegates to these. */
final class TimerExt {
    private TimerExt() {}

    private static long until(Date time) {
        if (time.getTime() < 0) {
            throw new IllegalArgumentException("Illegal execution time.");
        }
        return Math.max(0, time.getTime() - System.currentTimeMillis());
    }

    static void schedule(Timer self, TimerTask task, Date time) {
        self.schedule(task, until(time));
    }

    static void schedule(Timer self, TimerTask task, Date firstTime, long period) {
        self.schedule(task, until(firstTime), period);
    }

    static void scheduleAtFixedRate(Timer self, TimerTask task, Date firstTime, long period) {
        self.scheduleAtFixedRate(task, until(firstTime), period);
    }

    /** A cancelled task leaves its timer at once, so none is ever found here. */
    static int purge(Timer self) {
        return 0;
    }
}
