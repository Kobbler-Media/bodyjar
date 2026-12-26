package exec;

import java.util.Timer;
import java.util.TimerTask;

/** Questions about timers and timed waits a JVM has a definite answer to. */
public class Timers {
    static final int RUNS = 4;

    /** Notes when each run was due and when it began, and takes `work` milliseconds. */
    static class Noted extends TimerTask {
        final long[] due = new long[RUNS];
        final long[] began = new long[RUNS];
        final int work;
        int runs;

        Noted(int work) { this.work = work; }

        public void run() {
            long now = System.currentTimeMillis();
            pause(work);
            synchronized (this) {
                if (runs < RUNS) {
                    due[runs] = scheduledExecutionTime();
                    began[runs] = now;
                }
                runs++;
                notifyAll();
            }
        }

        synchronized void await(int n) throws InterruptedException {
            while (runs < n) wait();
        }
    }

    static class Throws extends TimerTask {
        public void run() { throw new IllegalStateException("expected by the test"); }
    }

    /** Cancels itself in its second run. */
    static class Quits extends Noted {
        String cancelled = "";

        Quits() { super(0); }

        public void run() {
            if (runs == 1) cancelled = cancel() + " " + cancel();
            super.run();
        }
    }

    static void pause(long ms) {
        try {
            Thread.sleep(ms);
        } catch (InterruptedException e) {
            throw new IllegalStateException(e.toString());
        }
    }

    static String fixedRate(Timer timer) throws InterruptedException {
        Noted task = new Noted(40);
        timer.scheduleAtFixedRate(task, 0, 25);
        task.await(RUNS);
        String steps = "";
        for (int i = 1; i < RUNS; i++) steps += (task.due[i] - task.due[i - 1]) + " ";
        return steps;
    }

    static String fixedDelay(Timer timer) throws InterruptedException {
        Noted task = new Noted(40);
        timer.schedule(task, 0, 60);
        task.await(RUNS);
        String fromTheStart = "";
        for (int i = 1; i < RUNS; i++) {
            fromTheStart += (task.due[i] <= task.began[i - 1] + 60 && task.due[i] >= task.due[i - 1] + 60) + " ";
        }
        return fromTheStart;
    }

    static String late(Timer timer) throws InterruptedException {
        Noted task = new Noted(0);
        timer.schedule(new Noted(80), 0);
        timer.schedule(task, 10);
        task.await(1);
        return (task.began[0] - task.due[0] >= 40) + " " + (task.scheduledExecutionTime() == task.due[0]);
    }

    static String throwing(Timer timer) {
        Noted other = new Noted(0);
        timer.schedule(other, 200);
        timer.schedule(new Throws(), 0);
        String complaint = "";
        try {
            for (int i = 0; i < 1000; i++) {
                timer.schedule(new Noted(0), 60000);
                pause(5);
            }
        } catch (IllegalStateException e) {
            complaint = "refused";
        }
        pause(300);
        return complaint + " " + other.runs;
    }

    static String cancelling(Timer timer) throws InterruptedException {
        Noted ran = new Noted(0);
        Noted waits = new Noted(0);
        Quits quits = new Quits();
        timer.schedule(ran, 0);
        timer.schedule(waits, 60000);
        timer.schedule(quits, 0, 5);
        ran.await(1);
        quits.await(2);
        pause(40);
        return ran.cancel() + " " + waits.cancel() + " " + waits.cancel() + " " + quits.cancelled + " " + quits.runs;
    }

    /** Whether the wait lasted until the notify. */
    static String waits() throws InterruptedException {
        final Object lock = new Object();
        final boolean[] notified = {false};
        Thread other = new Thread() {
            public void run() {
                pause(50);
                synchronized (lock) {
                    notified[0] = true;
                    lock.notifyAll();
                }
            }
        };
        synchronized (lock) {
            other.start();
            lock.wait(0, 0);
            boolean first = notified[0];
            lock.wait(0, 1);
            lock.wait(1, 999999);
            return first + " done";
        }
    }

    public static String test(int question) throws InterruptedException {
        Timer timer = new Timer(true);
        try {
            switch (question) {
                case 0: return fixedRate(timer);
                case 1: return fixedDelay(timer);
                case 2: return late(timer);
                case 3: return throwing(timer);
                case 4: return cancelling(timer);
                default: return waits();
            }
        } finally {
            timer.cancel();
        }
    }

    public static void main(String[] args) throws InterruptedException {
        for (int i = 0; i < 6; i++) System.out.println(test(i));
    }
}
