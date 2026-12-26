package org.dvb.media;

public class AspectRatioChangedEvent extends VideoFormatEvent {
    private final int newRatio;

    public AspectRatioChangedEvent(Object source, int newRatio) {
        super(source);
        this.newRatio = newRatio;
    }

    public int getNewRatio() {
        return newRatio;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",newRatio=" + newRatio + "]";
    }
}
