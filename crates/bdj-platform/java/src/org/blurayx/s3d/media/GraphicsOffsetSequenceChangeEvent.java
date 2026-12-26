package org.blurayx.s3d.media;

import java.util.EventObject;

public class GraphicsOffsetSequenceChangeEvent extends EventObject {
    private final int sequenceId;

    public GraphicsOffsetSequenceChangeEvent(GraphicsOffsetSequenceControl source, int sequenceId) {
        super(source);
        this.sequenceId = sequenceId;
    }

    public int getOffsetSequenceId() {
        return sequenceId;
    }
}
