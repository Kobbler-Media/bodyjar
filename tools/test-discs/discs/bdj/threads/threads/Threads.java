package threads;

import java.util.Timer;
import java.util.TimerTask;

import javax.tv.util.TVTimer;
import javax.tv.util.TVTimerSpec;
import javax.tv.util.TVTimerWentOffEvent;
import javax.tv.util.TVTimerWentOffListener;

import testdisc.TestXlet;

/** Yield loops, hand-over between threads, joins, interrupts and both timer classes. */
public class Threads extends TestXlet {
    private volatile boolean flag;
    private int turn;
    private int ticks;

    protected void test() throws Exception {
        Thread waker = new Thread("waker") {
            public void run() {
                flag = true;
            }
        };
        waker.start();
        while (!flag) {
            Thread.yield();
        }
        waker.join();
        board.say("yield loop left, alive " + waker.isAlive());

        final StringBuffer order = new StringBuffer();
        Thread[] players = new Thread[3];
        for (int i = 0; i < players.length; i++) {
            final int me = i;
            players[i] = new Thread("player " + i) {
                public void run() {
                    for (int round = 0; round < 3; round++) {
                        synchronized (order) {
                            while (turn != me) {
                                try {
                                    order.wait();
                                } catch (InterruptedException problem) {
                                    return;
                                }
                            }
                            order.append(me);
                            turn = (turn + 1) % 3;
                            order.notifyAll();
                        }
                    }
                }
            };
            players[i].start();
        }
        for (int i = 0; i < players.length; i++) {
            players[i].join();
        }
        board.say("order " + order);

        final boolean[] interrupted = new boolean[1];
        Thread sleeper = new Thread("sleeper") {
            public void run() {
                try {
                    sleep(60000);
                } catch (InterruptedException expected) {
                    interrupted[0] = true;
                }
            }
        };
        sleeper.start();
        Thread.sleep(100);
        sleeper.interrupt();
        sleeper.join(5000);
        board.say("interrupted " + interrupted[0]);

        Timer timer = new Timer(true);
        timer.schedule(new TimerTask() {
            public void run() {
                tick(this);
            }
        }, 20, 20);
        board.say("java timer " + waitTicks(5));

        ticks = 0;
        TVTimerSpec every = new TVTimerSpec();
        every.setDelayTime(30);
        every.setRepeat(true);
        every.addTVTimerWentOffListener(new TVTimerWentOffListener() {
            public void timerWentOff(TVTimerWentOffEvent event) {
                tick(null);
            }
        });
        TVTimerSpec scheduled = TVTimer.getTimer().scheduleTimerSpec(every);
        board.say("tv timer " + waitTicks(3));
        TVTimer.getTimer().deschedule(scheduled);
    }

    private synchronized void tick(TimerTask task) {
        ticks++;
        if (task != null && ticks >= 5) {
            task.cancel();
        }
        notifyAll();
    }

    private synchronized boolean waitTicks(int wanted) throws InterruptedException {
        long limit = System.currentTimeMillis() + 5000;
        while (ticks < wanted && System.currentTimeMillis() < limit) {
            wait(200);
        }
        return ticks >= wanted;
    }
}
