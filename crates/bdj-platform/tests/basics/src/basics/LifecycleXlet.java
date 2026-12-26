package basics;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;
import javax.tv.util.TVTimer;
import javax.tv.util.TVTimerSpec;
import javax.tv.util.TVTimerWentOffEvent;
import javax.tv.util.TVTimerWentOffListener;
import org.bodyjar.Callback;

/** Exercises the lifecycle, launch arguments, a repeating timer and callback queues. */
public class LifecycleXlet implements Xlet, TVTimerWentOffListener {

    private XletContext ctx;
    private boolean timerScheduled = false;

    public static void print(String s) {
        System.out.println(s);
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        print("init");
    }

    public void startXlet() throws XletStateChangeException {
        print("start");
        if (timerScheduled) {
            // Resume calls startXlet again, so schedule the timer only once.
            return;
        }
        timerScheduled = true;
        String[] args = (String[]) ctx.getXletProperty(XletContext.ARGS);
        print("args=" + (args == null ? -1 : args.length));
        TVTimer timer = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(20);
        spec.setRepeat(true);
        spec.addTVTimerWentOffListener(this);
        timer.scheduleTimerSpec(spec);
        print("timer-scheduled");
    }

    public void pauseXlet() {
        print("pause");
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        print("destroy force=" + force);
    }

    public void timerWentOff(TVTimerWentOffEvent e) {
        print("timer");
    }

    public static Callback makeAction(final String tag) {
        return new Callback() {
            protected void call() {
                print("action:" + tag);
            }
        };
    }

    public static Callback makeThrowingAction(final String tag) {
        return new Callback() {
            protected void call() {
                throw new RuntimeException("boom:" + tag);
            }
        };
    }
}