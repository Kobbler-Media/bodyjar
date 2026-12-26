package org.dvb.application;

import java.util.BitSet;
import org.davic.net.Locator;

public class AppIcon {
    private final Locator locator;
    private final BitSet flags;

    public AppIcon(Locator locator, BitSet flags) {
        this.locator = locator;
        this.flags = flags;
    }

    public Locator getLocator() {
        return locator;
    }

    public BitSet getIconFlags() {
        return flags;
    }
}
