package javax.tv.util;

import java.util.IdentityHashMap;
import java.util.Map;
import java.util.Timer;
import java.util.TimerTask;

/** An application's timer: one daemon thread, which ends with the application. */
final class ApplicationTimer extends TVTimer {
    private static final long FINEST_MS = 1;

    private final Timer timer = new Timer(true);
    /** The pending alarm of each spec. */
    private final Map alarms = new IdentityHashMap();

    /** A spec that is scheduled already starts over. */
    public synchronized TVTimerSpec scheduleTimerSpec(TVTimerSpec spec) throws TVTimerScheduleFailedException {
        if (spec == null) throw new TVTimerScheduleFailedException("no spec");
        deschedule(spec);
        Alarm alarm = new Alarm(spec);
        try {
            alarm.set();
        } catch (RuntimeException e) {
            throw new TVTimerScheduleFailedException("the timer refused the spec: " + e);
        }
        alarms.put(spec, alarm);
        return spec;
    }

    public synchronized void deschedule(TVTimerSpec spec) {
        Alarm alarm = (Alarm) alarms.remove(spec);
        if (alarm != null) alarm.cancel();
    }

    public long getMinRepeatInterval() {
        return FINEST_MS;
    }

    public long getGranularity() {
        return FINEST_MS;
    }

    synchronized void shutdown() {
        timer.cancel();
        alarms.clear();
    }

    private final class Alarm extends TimerTask {
        private final TVTimerSpec spec;

        Alarm(TVTimerSpec spec) {
            this.spec = spec;
        }

        /** An absolute time that has passed is due now. */
        void set() {
            long first = spec.getTime();
            if (spec.isAbsolute()) first = Math.max(first - System.currentTimeMillis(), 0);
            if (spec.isRepeat()) timer.scheduleAtFixedRate(this, first, Math.max(spec.getTime(), FINEST_MS));
            else timer.schedule(this, first);
        }

        public void run() {
            try {
                spec.notifyListeners(ApplicationTimer.this);
            } catch (Exception e) {
                System.err.println("a timer listener failed: " + e);
            }
            if (!spec.isRepeat()) expire();
        }

        /** Forgets this alarm, unless a listener has just scheduled the spec again. */
        private void expire() {
            synchronized (ApplicationTimer.this) {
                if (alarms.get(spec) == this) alarms.remove(spec);
            }
        }
    }
}
