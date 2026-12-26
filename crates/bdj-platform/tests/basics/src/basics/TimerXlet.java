package basics;

import javax.tv.util.TVTimer;
import javax.tv.util.TVTimerSpec;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

/** Creates one timer that is never scheduled and one that repeats. */
public class TimerXlet implements Xlet {

    public void initXlet(XletContext context) throws XletStateChangeException {
        System.out.println("init");
    }

    public void pauseXlet() {
    }

    public void startXlet() throws XletStateChangeException {
        new TVTimerSpec();
        TVTimer timer = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(50);
        spec.setRepeat(true);
        timer.scheduleTimerSpec(spec);
        System.out.println("timers-made");
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        System.out.println("destroy force=" + force);
    }
}