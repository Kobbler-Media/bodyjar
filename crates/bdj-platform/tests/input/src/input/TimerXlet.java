package input;

import javax.tv.util.TVTimer;
import javax.tv.util.TVTimerSpec;
import javax.tv.util.TVTimerWentOffEvent;
import javax.tv.util.TVTimerWentOffListener;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.ui.FrameAccurateAnimation;

/**
 * One timer behaviour per launch argument; timers.rs has the expectations. Delays the test must not
 * outrun are hours long: it moves the machine's clock.
 */
public class TimerXlet implements Xlet {

    private static final long HOUR = 3600 * 1000L;

    private XletContext ctx;

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        System.out.println("init");
    }

    public void pauseXlet() {
    }

    public void startXlet() throws XletStateChangeException {
        String[] args = (String[]) ctx.getXletProperty(XletContext.ARGS);
        String mode = (args != null && args.length > 0) ? args[0] : "";
        System.out.println("start");
        if ("fire".equals(mode)) {
            modeFire();
        } else if ("cancel".equals(mode)) {
            modeCancel();
        } else if ("resched".equals(mode)) {
            modeResched();
        } else if ("repeat".equals(mode)) {
            modeRepeat();
        } else if ("nullspec".equals(mode)) {
            modeNullSpec();
        } else if ("negtime".equals(mode)) {
            modeNegTime();
        } else if ("die".equals(mode)) {
            modeDie();
        } else if ("faa".equals(mode)) {
            modeFaa();
        } else {
            System.out.println("unknown-mode:" + mode);
        }
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        System.out.println("destroy force=" + force);
    }

    private TVTimerWentOffListener listen(final String tag) {
        return new TVTimerWentOffListener() {
            public void timerWentOff(TVTimerWentOffEvent e) {
                System.out.println(tag);
            }
        };
    }

    private void modeFire() {
        System.out.println("xlet-name:" + Thread.currentThread().getName());
        TVTimer t = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(60);
        spec.addTVTimerWentOffListener(listen("fire"));
        t.scheduleTimerSpec(spec);
        System.out.println("scheduled");
    }

    private void modeCancel() {
        TVTimer t = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(HOUR);
        spec.addTVTimerWentOffListener(listen("fire:late"));
        t.scheduleTimerSpec(spec);
        t.deschedule(spec);
        System.out.println("cancelled");
    }

    private void modeResched() {
        TVTimer t = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.addTVTimerWentOffListener(listen("fire:resched"));
        // Shorter first: a surviving long one would be descheduled when the short one fired.
        spec.setDelayTime(HOUR);
        t.scheduleTimerSpec(spec);
        spec.setDelayTime(3 * HOUR);
        t.scheduleTimerSpec(spec);
        System.out.println("rescheduled");
    }

    private void modeRepeat() {
        final TVTimer t = TVTimer.getTimer();
        final TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(30);
        spec.setRepeat(true);
        final int[] n = { 0 };
        spec.addTVTimerWentOffListener(new TVTimerWentOffListener() {
            public void timerWentOff(TVTimerWentOffEvent e) {
                n[0]++;
                System.out.println("fire:" + n[0]);
                if (n[0] == 3) {
                    t.deschedule(spec);
                }
            }
        });
        t.scheduleTimerSpec(spec);
        System.out.println("repeat-scheduled");
    }

    private void modeNullSpec() {
        try {
            TVTimer.getTimer().scheduleTimerSpec(null);
            System.out.println("no-fault");
        } catch (Exception ex) {
            System.out.println("caught:" + ex.getClass().getName());
        }
    }

    private void modeNegTime() {
        try {
            new TVTimerSpec().setTime(-1);
            System.out.println("no-fault");
        } catch (Exception ex) {
            System.out.println("caught:" + ex.getClass().getName());
        }
        try {
            new TVTimerSpec().setDelayTime(-1);
            System.out.println("no-fault");
        } catch (Exception ex) {
            System.out.println("caught:" + ex.getClass().getName());
        }
        System.out.println("negtime-done");
    }

    private void modeDie() {
        TVTimer t = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(20);
        spec.setRepeat(true);
        spec.addTVTimerWentOffListener(listen("tick"));
        t.scheduleTimerSpec(spec);
        System.out.println("timer-running");
    }

    private void modeFaa() {
        float r1 = FrameAccurateAnimation.getDefaultFrameRate();
        float r2 = FrameAccurateAnimation.getDefaultFrameRate();
        System.out.println("faa:" + (r1 == r2)
                + ":" + (r1 == FrameAccurateAnimation.FRAME_RATE_25));
        TVTimer t = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(40);
        spec.addTVTimerWentOffListener(new TVTimerWentOffListener() {
            public void timerWentOff(TVTimerWentOffEvent e) {
                boolean eq = FrameAccurateAnimation.getDefaultFrameRate()
                        == FrameAccurateAnimation.FRAME_RATE_25;
                System.out.println("faa-timer:" + eq);
            }
        });
        t.scheduleTimerSpec(spec);
        System.out.println("faa-scheduled");
    }
}