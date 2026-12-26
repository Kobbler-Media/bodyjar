package org.blurayx.s3d.media;

import javax.media.Control;

public interface AlignedSubtitleControl extends Control {
    int NOT_ALIGNED = 0;
    int TOP_ALIGNED = 2;
    int BOTTOM_ALIGNED = 3;

    int getAlignedSubtitle();

    void setAlignedSubtitle(int value) throws IllegalArgumentException;

    void addAlignedSubtitleChangeListener(AlignedSubtitleChangeListener alignedSubtitleChangeListener);

    void removeAlignedSubtitleChangeListener(AlignedSubtitleChangeListener alignedSubtitleChangeListener);
}
