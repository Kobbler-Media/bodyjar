package org.dvb.media;

public class DFCChangedEvent extends VideoFormatEvent {
    private final int newDFC;

    public DFCChangedEvent(Object source, int newDFC) {
        super(source);
        this.newDFC = newDFC;
    }

    public int getNewDFC() {
        return newDFC;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",newDFC=" + newDFC + "]";
    }
}
