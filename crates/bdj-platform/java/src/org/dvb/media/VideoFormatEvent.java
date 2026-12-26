package org.dvb.media;

import java.util.EventObject;

public abstract class VideoFormatEvent extends EventObject {
    protected final Object source;

    public VideoFormatEvent(Object source) {
        super(source);
        this.source = source;
    }

    public Object getSource() {
        return source;
    }
}
