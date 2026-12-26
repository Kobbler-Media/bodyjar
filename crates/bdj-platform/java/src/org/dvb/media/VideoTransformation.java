package org.dvb.media;

import java.awt.Rectangle;
import org.havi.ui.HScreenPoint;

public class VideoTransformation {
    private Rectangle clip;
    private float horizontal;
    private float vertical;
    private HScreenPoint position;

    public VideoTransformation() {
        this(null, 1, 1, new HScreenPoint(0, 0));
    }

    public VideoTransformation(Rectangle clipRect, float horizontalScalingFactor, float verticalScalingFactor,
            HScreenPoint location) {
        setClipRegion(clipRect);
        setScalingFactors(horizontalScalingFactor, verticalScalingFactor);
        setVideoPosition(location);
    }

    public void setClipRegion(Rectangle clipRect) {
        clip = clipRect == null ? null : new Rectangle(clipRect);
    }

    public Rectangle getClipRegion() {
        return clip == null ? null : new Rectangle(clip);
    }

    public void setScalingFactors(float horizontalScalingFactor, float verticalScalingFactor) {
        horizontal = horizontalScalingFactor;
        vertical = verticalScalingFactor;
    }

    public float[] getScalingFactors() {
        return new float[] {horizontal, vertical};
    }

    public void setVideoPosition(HScreenPoint location) {
        position = new HScreenPoint(location.x, location.y);
    }

    public HScreenPoint getVideoPosition() {
        return new HScreenPoint(position.x, position.y);
    }

    public boolean isPanAndScan() {
        return false;
    }
}
