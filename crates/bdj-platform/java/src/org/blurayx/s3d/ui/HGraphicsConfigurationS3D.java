package org.blurayx.s3d.ui;

import org.havi.ui.HConfigurationException;
import org.havi.ui.HGraphicsConfiguration;
import org.havi.ui.HPermissionDeniedException;

/** The output is never stereoscopic: the graphics plane has no offset. */
public class HGraphicsConfigurationS3D extends HGraphicsConfiguration {
    public int getOffsetValue() {
        return 0;
    }

    public void setOffsetValue(int offset) throws HPermissionDeniedException, HConfigurationException {
        throw new HConfigurationException("no stereoscopic output");
    }
}
