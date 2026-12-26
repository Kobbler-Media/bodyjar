package org.dvb.media;

public interface BackgroundVideoPresentationControl extends VideoPresentationControl {
    boolean setVideoTransformation(VideoTransformation videoTransformation);

    VideoTransformation getVideoTransformation();

    VideoTransformation getClosestMatch(VideoTransformation videoTransformation);
}
