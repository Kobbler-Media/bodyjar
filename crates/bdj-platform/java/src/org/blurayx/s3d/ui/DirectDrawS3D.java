package org.blurayx.s3d.ui;

import java.awt.Image;
import java.awt.Rectangle;

/** Drawing for stereoscopic output, which there is none of. */
public class DirectDrawS3D {
    public static DirectDrawS3D getInstance() {
        return null;
    }

    public void drawStereoscopic(Image leftImage, int leftX, int leftY, Rectangle[] leftUpdateAreas,
            Image rightImage, int rightX, int rightY, Rectangle[] rightUpdateAreas) {
        throw new UnsupportedOperationException("no stereoscopic output");
    }

    public void drawStereoscopicImages(Image[] leftImages, int[] leftXs, int[] leftYs, Rectangle[] leftUpdateAreas,
            Image[] rightImages, int[] rightXs, int[] rightYs, Rectangle[] rightUpdateAreas) {
        throw new UnsupportedOperationException("no stereoscopic output");
    }
}
