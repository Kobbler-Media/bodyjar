package org.bodyjar.media;

import javax.media.GainChangeEvent;
import javax.media.GainChangeListener;
import javax.media.GainControl;
import org.bluray.media.OverallGainControl;
import org.bluray.media.PrimaryGainControl;
import org.bluray.media.SecondaryGainControl;

/** A volume the application may set. The host keeps the real one. */
class GainSetting extends PlayerControl implements GainControl {
    private final Listeners listeners = new Listeners();
    private boolean mute;
    private float decibels;
    private float level = 1;

    static final class Overall extends GainSetting implements OverallGainControl {
    }

    static final class Primary extends GainSetting implements PrimaryGainControl {
    }

    static final class Secondary extends GainSetting implements SecondaryGainControl {
    }

    private void set(boolean mute, float decibels, float level) {
        if (this.mute == mute && this.decibels == decibels && this.level == level) return;
        this.mute = mute;
        this.decibels = decibels;
        this.level = level;
        listeners.post(new GainChangeEvent(this, mute, decibels, level));
    }

    public synchronized void setMute(boolean mute) {
        set(mute, decibels, level);
    }

    public synchronized boolean getMute() {
        return mute;
    }

    public synchronized float setDB(float gain) {
        set(mute, gain, Math.max(0, Math.min(1, (float) Math.pow(10, gain / 10))));
        return decibels;
    }

    public synchronized float getDB() {
        return decibels;
    }

    public synchronized float setLevel(float wanted) {
        float within = Math.max(0, Math.min(1, wanted));
        set(mute, 10 * (float) (Math.log(within) / Math.log(10)), within);
        return level;
    }

    public synchronized float getLevel() {
        return level;
    }

    public void addGainChangeListener(GainChangeListener listener) {
        listeners.add(listener);
    }

    public void removeGainChangeListener(GainChangeListener listener) {
        listeners.remove(listener);
    }
}
