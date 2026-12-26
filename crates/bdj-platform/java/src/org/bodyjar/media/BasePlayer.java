package org.bodyjar.media;

import java.awt.Component;
import java.io.IOException;
import javax.media.Clock;
import javax.media.ClockStoppedException;
import javax.media.Control;
import javax.media.Controller;
import javax.media.ControllerClosedEvent;
import javax.media.ControllerErrorEvent;
import javax.media.ControllerEvent;
import javax.media.ControllerListener;
import javax.media.DeallocateEvent;
import javax.media.EndOfMediaEvent;
import javax.media.GainControl;
import javax.media.IncompatibleSourceException;
import javax.media.IncompatibleTimeBaseException;
import javax.media.Manager;
import javax.media.MediaTimeSetEvent;
import javax.media.NotPrefetchedError;
import javax.media.NotRealizedError;
import javax.media.PrefetchCompleteEvent;
import javax.media.RateChangeEvent;
import javax.media.RealizeCompleteEvent;
import javax.media.StartEvent;
import javax.media.StopByRequestEvent;
import javax.media.StopTimeChangeEvent;
import javax.media.Time;
import javax.media.TimeBase;
import javax.media.TransitionEvent;
import javax.media.protocol.DataSource;
import javax.tv.locator.Locator;
import javax.tv.service.selection.ServiceMediaHandler;
import org.bluray.media.OverallGainControl;

/** The JMF state machine. State changes happen on the caller's thread; listeners hear of them on their own. */
abstract class BasePlayer implements ServiceMediaHandler {
    private static final Time LATENCY = new Time(0.1);

    final Listeners listeners = new Listeners();
    private Control[] controls = new Control[0];
    private volatile int state = Unrealized;
    private volatile boolean closed;
    private Time stopTime = Clock.RESET;
    private float rate = 1;

    /** Get hold of the media, to start at `time` ms; null, or what went wrong. */
    abstract ControllerErrorEvent cue();

    abstract void begin();

    /** Playback ends, at the application's wish. */
    abstract void halt();

    abstract void free();

    abstract long now();

    abstract void moveTo(long nanoseconds);

    boolean changeRate(float wanted) {
        return true;
    }

    void setControls(Control[] all) {
        controls = all;
    }

    void post(ControllerEvent event) {
        listeners.post(event);
    }

    boolean isClosed() {
        return closed;
    }

    private void requireRealized() {
        if (state < Realized) throw new NotRealizedError("Player Unrealized");
    }

    public int getState() {
        return state;
    }

    public int getTargetState() {
        return state;
    }

    public void setSource(DataSource source) throws IOException, IncompatibleSourceException {
        throw new IncompatibleSourceException();
    }

    public void realize() {
        synchronized (Transport.LOCK) {
            if (!closed) realized();
        }
    }

    private void realized() {
        int before = state;
        if (before == Unrealized) {
            post(new TransitionEvent(this, Unrealized, Realizing, Realized));
            before = Realizing;
            state = Realized;
        }
        post(new RealizeCompleteEvent(this, before, state, state));
    }

    public void prefetch() {
        synchronized (Transport.LOCK) {
            if (!closed) prefetched();
        }
    }

    private boolean prefetched() {
        if (state == Unrealized) realized();
        int before = state;
        if (before == Realized) {
            post(new TransitionEvent(this, Realized, Prefetching, Prefetched));
            ControllerErrorEvent error = cue();
            if (error != null) {
                post(error);
                return false;
            }
            before = Prefetching;
            state = Prefetched;
        }
        post(new PrefetchCompleteEvent(this, before, state, state));
        return true;
    }

    public void start() {
        start(null);
    }

    public void syncStart(Time at) {
        if (state != Prefetched) throw new NotPrefetchedError("syncStart");
        start(at);
    }

    private void start(Time at) {
        synchronized (Transport.LOCK) {
            if (closed) return;
            int before = state;
            if (before != Started) {
                if (before != Prefetched && !prefetched()) return;
                ControllerErrorEvent error = before == Prefetched ? cue() : null;
                if (error != null) {
                    post(error);
                    return;
                }
                before = Prefetched;
                state = Started;
                begin();
            }
            post(new StartEvent(this, before, Started, Started, getMediaTime(), at));
        }
    }

    public void stop() {
        synchronized (Transport.LOCK) {
            if (closed) return;
            int before = state;
            if (before == Started) {
                halt();
                state = Prefetched;
            }
            post(new StopByRequestEvent(this, before, state, state, getMediaTime()));
        }
    }

    public void deallocate() {
        synchronized (Transport.LOCK) {
            if (closed) return;
            if (state == Started) stop();
            int before = state;
            if (before > Realized) {
                free();
                state = Realized;
            }
            post(new DeallocateEvent(this, before, state, state, getMediaTime()));
        }
    }

    public void close() {
        synchronized (Transport.LOCK) {
            if (closed) return;
            deallocate();
            closed = true;
            Transport.release(this);
        }
        post(new ControllerClosedEvent(this));
    }

    /** The media ran out. */
    void ended() {
        if (state != Started) return;
        state = Prefetched;
        post(new EndOfMediaEvent(this, Started, Prefetched, Prefetched, getMediaTime()));
    }

    public Control[] getControls() {
        Control[] all = new Control[controls.length];
        System.arraycopy(controls, 0, all, 0, all.length);
        return all;
    }

    public Control getControl(String name) {
        Class wanted;
        try {
            wanted = Class.forName(name);
        } catch (Exception e) {
            return null;
        }
        return find(wanted);
    }

    Control find(Class wanted) {
        for (int i = 0; i < controls.length; i++) {
            if (wanted.isInstance(controls[i])) return controls[i];
        }
        return null;
    }

    public GainControl getGainControl() {
        requireRealized();
        return (GainControl) find(OverallGainControl.class);
    }

    public void addController(Controller controller) throws IncompatibleTimeBaseException {
        requireRealized();
        throw new IncompatibleTimeBaseException();
    }

    public void removeController(Controller controller) {
        requireRealized();
    }

    public Component getControlPanelComponent() {
        requireRealized();
        return null;
    }

    public Component getVisualComponent() {
        requireRealized();
        return null;
    }

    public void addControllerListener(ControllerListener listener) {
        listeners.add(listener);
    }

    public void removeControllerListener(ControllerListener listener) {
        listeners.remove(listener);
    }

    public Time getStartLatency() {
        requireRealized();
        return LATENCY;
    }

    public TimeBase getTimeBase() {
        requireRealized();
        return Manager.getSystemTimeBase();
    }

    public void setTimeBase(TimeBase master) throws IncompatibleTimeBaseException {
        requireRealized();
        if (master != null && master != Manager.getSystemTimeBase()) throw new IncompatibleTimeBaseException();
    }

    public Time getStopTime() {
        return stopTime;
    }

    public void setStopTime(Time time) {
        requireRealized();
        stopTime = time;
        post(new StopTimeChangeEvent(this, time));
    }

    public Time getMediaTime() {
        return new Time(getMediaNanoseconds());
    }

    public long getMediaNanoseconds() {
        synchronized (Transport.LOCK) {
            return now();
        }
    }

    public Time getSyncTime() {
        return getMediaTime();
    }

    public void setMediaTime(Time time) {
        requireRealized();
        synchronized (Transport.LOCK) {
            if (closed) return;
            moveTo(Math.max(0, time.getNanoseconds()));
            post(new MediaTimeSetEvent(this, getMediaTime()));
        }
    }

    public Time mapToTimeBase(Time time) throws ClockStoppedException {
        if (state != Started) throw new ClockStoppedException();
        long ahead = time.getNanoseconds() - getMediaNanoseconds();
        return new Time(getTimeBase().getNanoseconds() + (long) (ahead / rate));
    }

    public float getRate() {
        return rate;
    }

    /** Backwards is refused: the rate stays as it is. */
    public float setRate(float wanted) {
        requireRealized();
        synchronized (Transport.LOCK) {
            if (!closed && wanted >= 0 && (state != Started || changeRate(wanted))) rateChanged(wanted);
            return rate;
        }
    }

    void rateChanged(float now) {
        if (now == rate) return;
        rate = now;
        post(new RateChangeEvent(this, now));
    }

    public Locator[] getServiceContentLocators() {
        return new Locator[0];
    }

    /** Something happened on the disc; the numbers are navigator.rs's `BdjEvent`. */
    public boolean statusEvent(int event, int value) {
        return !closed;
    }
}
