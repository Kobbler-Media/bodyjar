package org.dvb.media;

import java.util.EventObject;

public class SubtitleNotSelectedEvent extends EventObject {
    protected final Object source;

    public SubtitleNotSelectedEvent(Object source) {
        super(source);
        this.source = source;
    }

    public Object getSource() {
        return source;
    }
}
