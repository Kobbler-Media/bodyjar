package org.blurayx.s3d.media;

import javax.media.Control;

public interface GraphicsOffsetSequenceControl extends Control {
    int getSequenceId();

    void setSequenceId(int value) throws IllegalArgumentException;

    void addOffsetSequenceChangeListener(GraphicsOffsetSequenceChangeListener graphicsOffsetSequenceChangeListener);

    void removeOffsetSequenceChangeListener(GraphicsOffsetSequenceChangeListener graphicsOffsetSequenceChangeListener);
}
