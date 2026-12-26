package org.davic.media;

import org.davic.net.Locator;

public class MediaLocator extends javax.media.MediaLocator {
    public MediaLocator(Locator locator) {
        super(locator.toExternalForm());
    }
}
