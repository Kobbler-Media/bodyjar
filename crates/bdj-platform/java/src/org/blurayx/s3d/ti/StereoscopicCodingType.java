package org.blurayx.s3d.ti;

import org.bluray.ti.CodingType;

public class StereoscopicCodingType {
    public static final CodingType MPEG4_MVC_VIDEO = new Named("MPEG4_MVC_VIDEO");

    /** CodingType's constructor is protected. */
    private static class Named extends CodingType {
        Named(String name) {
            super(name);
        }
    }
}
