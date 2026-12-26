package javax.media;

import java.util.EventObject;

public class GainChangeEvent extends EventObject implements MediaEvent {
    private final GainControl source;
    private final boolean mute;
    private final float dB;
    private final float level;

    public GainChangeEvent(GainControl source, boolean mute, float dB, float level) {
        super(source);
        this.source = source;
        this.mute = mute;
        this.dB = dB;
        this.level = level;
    }

    public GainControl getSourceGainControl() {
        return source;
    }

    public boolean getMute() {
        return mute;
    }

    public float getDB() {
        return dB;
    }

    public float getLevel() {
        return level;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",mute=" + mute + ",db=" + dB + ",level=" + level + "]";
    }

    public Object getSource() {
        return source;
    }
}
