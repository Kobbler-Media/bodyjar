package org.bodyjar.media;

import org.dvb.media.VideoFormatControl;
import org.dvb.media.VideoFormatListener;
import org.dvb.media.VideoTransformation;

/** The shape of the film's picture. */
final class VideoFormat extends PlayerControl implements VideoFormatControl {
    private static final int SMALLEST_HD = 720;

    private final DiscPlayer player;
    private final Listeners listeners = new Listeners();

    VideoFormat(DiscPlayer player) {
        this.player = player;
    }

    public int getAspectRatio() {
        MainVideo video = (MainVideo) player.find(MainVideo.class);
        return video.getInputVideoSize().height >= SMALLEST_HD ? ASPECT_RATIO_16_9 : ASPECT_RATIO_UNKNOWN;
    }

    public int getActiveFormatDefinition() {
        return AFD_NOT_PRESENT;
    }

    public int getDecoderFormatConversion() {
        return DFC_PROCESSING_NONE;
    }

    public VideoTransformation getVideoTransformation(int conversion) {
        return new VideoTransformation();
    }

    public int getDisplayAspectRatio() {
        return DAR_16_9;
    }

    public boolean isPlatform() {
        return true;
    }

    public void addVideoFormatListener(VideoFormatListener listener) {
        listeners.add(listener);
    }

    public void removeVideoFormatListener(VideoFormatListener listener) {
        listeners.remove(listener);
    }
}
