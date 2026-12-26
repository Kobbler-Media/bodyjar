package javax.tv.util;

public class TVTimerSpec {
    public TVTimerSpec() {
    }

    public long getTime() {
        return 0;
    }

    public void setTime(long time) {
    }

    public void setAbsolute(boolean absolute) {
    }

    public void setAbsoluteTime(long when) {
    }

    public void setDelayTime(long delay) {
    }

    public void setRegular(boolean regular) {
    }

    public void setRepeat(boolean repeat) {
    }

    public boolean isAbsolute() {
        return false;
    }

    public boolean isRegular() {
        return false;
    }

    public boolean isRepeat() {
        return false;
    }

    public void addTVTimerWentOffListener(TVTimerWentOffListener l) {
    }

    public void removeTVTimerWentOffListener(TVTimerWentOffListener l) {
    }

    public void notifyListeners(TVTimer source) {
    }
}