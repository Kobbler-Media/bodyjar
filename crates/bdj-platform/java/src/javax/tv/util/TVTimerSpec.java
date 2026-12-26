package javax.tv.util;

import java.io.Serializable;
import java.util.ArrayList;
import java.util.List;

public class TVTimerSpec implements Serializable {
    private boolean absolute = true;
    private boolean repeat;
    private boolean regular = true;
    private long time;
    private final List listeners = new ArrayList();

    public void setAbsolute(boolean absolute) {
        this.absolute = absolute;
    }

    public boolean isAbsolute() {
        return absolute;
    }

    public void setRepeat(boolean repeat) {
        this.repeat = repeat;
    }

    public boolean isRepeat() {
        return repeat;
    }

    public void setRegular(boolean regular) {
        this.regular = regular;
    }

    public boolean isRegular() {
        return regular;
    }

    public void setTime(long time) {
        if (time < 0) {
            throw new IllegalArgumentException("negative time");
        }
        this.time = time;
    }

    public long getTime() {
        return time;
    }

    public void setAbsoluteTime(long when) {
        setTime(when);
        absolute = true;
        repeat = false;
    }

    public void setDelayTime(long delay) {
        setTime(delay);
        absolute = false;
        repeat = false;
    }

    public void addTVTimerWentOffListener(TVTimerWentOffListener l) {
        synchronized (listeners) {
            if (l != null && !contains(l)) {
                listeners.add(l);
            }
        }
    }

    public void removeTVTimerWentOffListener(TVTimerWentOffListener l) {
        synchronized (listeners) {
            for (int i = listeners.size(); --i >= 0;) {
                if (listeners.get(i) == l) {
                    listeners.remove(i);
                }
            }
        }
    }

    private boolean contains(TVTimerWentOffListener l) {
        for (int i = 0; i < listeners.size(); i++) {
            if (listeners.get(i) == l) {
                return true;
            }
        }
        return false;
    }

    public void notifyListeners(TVTimer source) {
        Object[] all;
        synchronized (listeners) {
            all = listeners.toArray();
        }
        for (int i = 0; i < all.length; i++) {
            ((TVTimerWentOffListener) all[i]).timerWentOff(new TVTimerWentOffEvent(source, this));
        }
    }
}
