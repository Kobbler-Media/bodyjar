package org.blurayx.s3d.ui;

import java.io.IOException;
import org.havi.ui.HBackgroundImage;
import org.havi.ui.HConfigurationException;
import org.havi.ui.HPermissionDeniedException;
import org.havi.ui.HScreenRectangle;
import org.havi.ui.HStillImageBackgroundConfiguration;

/** The output is never stereoscopic, so pairs of pictures are refused. */
public class HBackgroundConfigurationS3D extends HStillImageBackgroundConfiguration {
    public void displayImage(HBackgroundImage left, HBackgroundImage right)
            throws IOException, HPermissionDeniedException, HConfigurationException {
        throw new HConfigurationException("no stereoscopic output");
    }

    public void displayImage(HBackgroundImage left, HBackgroundImage right, HScreenRectangle leftArea,
            HScreenRectangle rightArea) throws IOException, HPermissionDeniedException, HConfigurationException {
        throw new HConfigurationException("no stereoscopic output");
    }
}
