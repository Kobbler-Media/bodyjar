package org.blurayx.s3d.media;

import java.util.EventListener;

public interface GraphicsOffsetSequenceChangeListener extends EventListener {
    void offsetSequenceChange(GraphicsOffsetSequenceChangeEvent graphicsOffsetSequenceChangeEvent);
}
