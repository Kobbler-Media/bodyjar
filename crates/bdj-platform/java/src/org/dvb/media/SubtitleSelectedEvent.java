package org.dvb.media;

import java.util.EventObject;

public class SubtitleSelectedEvent extends EventObject {
    protected final Object source;

    public SubtitleSelectedEvent(Object source) {
        super(source);
        this.source = source;
    }

    public Object getSource() {
        return source;
    }
}
