package org.bodyjar.media;

import java.awt.Dimension;
import java.awt.Rectangle;
import org.dvb.media.VideoPresentationControl;
import org.havi.ui.HScreenRectangle;
import org.bodyjar.DiscTitles;

/** A video, cut to a part of itself and scaled into a part of the screen. */
abstract class VideoSetting extends StreamSetting implements VideoPresentationControl {
    static final Dimension SCREEN = new Dimension(1920, 1080);
    private static final float SMALLEST = 0.001f;
    private static final float LARGEST = 4;

    private HScreenRectangle source = new HScreenRectangle(0, 0, 1, 1);
    private HScreenRectangle destination = new HScreenRectangle(0, 0, 1, 1);

    VideoSetting(DiscPlayer player, String kind) {
        super(player, kind);
    }

    int languageRegister() {
        return Transport.AUDIO_LANGUAGE;
    }

    /** The window changed. */
    void show() {
    }

    void place(HScreenRectangle part, HScreenRectangle window) {
        source = part;
        destination = window;
        show();
    }

    static HScreenRectangle share(Rectangle part, Dimension whole) {
        return new HScreenRectangle((float) part.x / whole.width, (float) part.y / whole.height,
            (float) part.width / whole.width, (float) part.height / whole.height);
    }

    static Rectangle pixels(HScreenRectangle part, Dimension whole) {
        int x = Math.round(part.x * whole.width);
        int y = Math.round(part.y * whole.height);
        return new Rectangle(x, y, Math.round(part.width * whole.width), Math.round(part.height * whole.height));
    }

    private static HScreenRectangle onScreen(HScreenRectangle r) {
        float left = Math.max(0, Math.min(1, r.x));
        float top = Math.max(0, Math.min(1, r.y));
        return new HScreenRectangle(left, top,
            Math.max(0, Math.min(1, r.x + r.width)) - left, Math.max(0, Math.min(1, r.y + r.height)) - top);
    }

    HScreenRectangle source() {
        return source;
    }

    HScreenRectangle destination() {
        return destination;
    }

    public Dimension getInputVideoSize() {
        PlayListFacts facts = player.facts();
        int[] size = facts == null ? null : DiscTitles.videoSize(facts.id, player.playItem());
        return size == null ? new Dimension(SCREEN) : new Dimension(size[0], size[1]);
    }

    public Dimension getVideoSize() {
        return pixels(destination, SCREEN).getSize();
    }

    public HScreenRectangle getActiveVideoArea() {
        return new HScreenRectangle(destination.x, destination.y, destination.width, destination.height);
    }

    public HScreenRectangle getActiveVideoAreaOnScreen() {
        return onScreen(destination);
    }

    public HScreenRectangle getTotalVideoArea() {
        return getActiveVideoArea();
    }

    public HScreenRectangle getTotalVideoAreaOnScreen() {
        return getActiveVideoAreaOnScreen();
    }

    public boolean supportsClipping() {
        return true;
    }

    public Rectangle getClipRegion() {
        return pixels(source, getInputVideoSize());
    }

    public Rectangle setClipRegion(Rectangle clip) {
        place(clip == null ? new HScreenRectangle(0, 0, 1, 1) : onScreen(share(clip, getInputVideoSize())), destination);
        return getClipRegion();
    }

    public float[] supportsArbitraryHorizontalScaling() {
        return new float[] {SMALLEST, LARGEST};
    }

    public float[] supportsArbitraryVerticalScaling() {
        return new float[] {SMALLEST, LARGEST};
    }

    public float[] getHorizontalScalingFactors() {
        return null;
    }

    public float[] getVerticalScalingFactors() {
        return null;
    }

    public byte getPositioningCapability() {
        return POS_CAP_FULL;
    }
}
