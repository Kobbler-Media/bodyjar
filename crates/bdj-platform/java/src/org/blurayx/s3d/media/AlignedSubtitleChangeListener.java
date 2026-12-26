package org.blurayx.s3d.media;

import java.util.EventListener;

public interface AlignedSubtitleChangeListener extends EventListener {
    void alignedSubtitleChange(AlignedSubtitleChangeEvent alignedSubtitleChangeEvent);
}
