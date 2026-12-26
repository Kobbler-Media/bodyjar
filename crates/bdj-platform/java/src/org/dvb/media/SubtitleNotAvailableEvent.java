package org.dvb.media;

import java.util.EventObject;

public class SubtitleNotAvailableEvent extends EventObject {
    protected final Object source;

    public SubtitleNotAvailableEvent(Object source) {
        super(source);
        this.source = source;
    }

    public Object getSource() {
        return source;
    }
}
