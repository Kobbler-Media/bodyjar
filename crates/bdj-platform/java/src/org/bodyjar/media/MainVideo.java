package org.bodyjar.media;

import java.awt.Dimension;
import java.awt.Rectangle;
import java.awt.Toolkit;
import javax.tv.media.AWTVideoSize;
import javax.tv.media.AWTVideoSizeControl;
import org.dvb.media.BackgroundVideoPresentationControl;
import org.dvb.media.VideoTransformation;
import org.havi.ui.HScreenPoint;
import org.havi.ui.HScreenRectangle;

/** The film's window. */
final class MainVideo extends VideoSetting implements BackgroundVideoPresentationControl, AWTVideoSizeControl {
    MainVideo(DiscPlayer player) {
        super(player, "V1");
    }

    public int getCurrentStreamNumber() {
        return 1;
    }

    void choose(int number) {
    }

    void show() {
        HScreenRectangle part = source();
        HScreenRectangle window = destination();
        Transport.showVideo(new float[] {part.x, part.y, part.width, part.height,
            window.x, window.y, window.width, window.height});
    }

    /** AWT places the video in pixels of the graphics plane, which may be smaller than the screen. */
    private static Dimension graphics() {
        return Toolkit.getDefaultToolkit().getScreenSize();
    }

    public AWTVideoSize getSize() {
        return new AWTVideoSize(getClipRegion(), pixels(destination(), graphics()));
    }

    public AWTVideoSize getDefaultSize() {
        return new AWTVideoSize(new Rectangle(getInputVideoSize()), new Rectangle(graphics()));
    }

    public Dimension getSourceVideoSize() {
        return getInputVideoSize();
    }

    public AWTVideoSize checkSize(AWTVideoSize size) {
        Rectangle part = size.getSource().intersection(new Rectangle(getInputVideoSize()));
        return new AWTVideoSize(part.isEmpty() ? new Rectangle() : part, size.getDestination());
    }

    public boolean setSize(AWTVideoSize size) {
        AWTVideoSize allowed = checkSize(size);
        place(share(allowed.getSource(), getInputVideoSize()), share(allowed.getDestination(), graphics()));
        return true;
    }

    public VideoTransformation getVideoTransformation() {
        Rectangle part = getClipRegion();
        Rectangle window = pixels(destination(), SCREEN);
        return new VideoTransformation(part, (float) window.width / Math.max(1, part.width),
            (float) window.height / Math.max(1, part.height), new HScreenPoint(destination().x, destination().y));
    }

    public VideoTransformation getClosestMatch(VideoTransformation wanted) {
        return wanted;
    }

    public boolean setVideoTransformation(VideoTransformation wanted) {
        if (wanted == null) return false;
        Dimension whole = getInputVideoSize();
        Rectangle part = wanted.getClipRegion() == null ? new Rectangle(whole) : wanted.getClipRegion();
        float[] scales = wanted.getScalingFactors();
        HScreenPoint corner = wanted.getVideoPosition();
        place(share(part, whole), new HScreenRectangle(corner.x, corner.y,
            part.width * scales[0] / SCREEN.width, part.height * scales[1] / SCREEN.height));
        return true;
    }
}
