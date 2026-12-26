package org.blurayx.uhd.ti;

import org.bluray.ti.CodingType;

public class UHDCodingType {
    public static final CodingType HEVC_VIDEO = new Named("HEVC_VIDEO");

    /** CodingType's constructor is protected. */
    private static class Named extends CodingType {
        Named(String name) {
            super(name);
        }
    }
}
