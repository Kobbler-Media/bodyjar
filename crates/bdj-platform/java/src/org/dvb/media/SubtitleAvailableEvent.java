package org.dvb.media;

import java.util.EventObject;

public class SubtitleAvailableEvent extends EventObject {
    protected final Object source;

    public SubtitleAvailableEvent(Object source) {
        super(source);
        this.source = source;
    }

    public Object getSource() {
        return source;
    }
}
