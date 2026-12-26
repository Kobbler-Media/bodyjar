package org.blurayx.s3d.media;

import java.util.EventObject;

public class AlignedSubtitleChangeEvent extends EventObject {
    private final int subtitleAlignment;

    public AlignedSubtitleChangeEvent(AlignedSubtitleControl source, int subtitleAlignment) {
        super(source);
        this.subtitleAlignment = subtitleAlignment;
    }

    public int getAlignedSubtitle() {
        return subtitleAlignment;
    }
}
