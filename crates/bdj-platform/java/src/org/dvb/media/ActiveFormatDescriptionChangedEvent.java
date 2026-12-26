package org.dvb.media;

public class ActiveFormatDescriptionChangedEvent extends VideoFormatEvent {
    private final int newFormat;

    public ActiveFormatDescriptionChangedEvent(Object source, int newFormat) {
        super(source);
        this.newFormat = newFormat;
    }

    public int getNewFormat() {
        return newFormat;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",newFormat=" + newFormat + "]";
    }
}
