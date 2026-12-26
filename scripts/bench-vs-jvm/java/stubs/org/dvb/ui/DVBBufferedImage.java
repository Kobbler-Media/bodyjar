package org.dvb.ui;

import java.awt.Graphics;
import java.awt.image.BufferedImage;

/** Real classes extend Image directly; only the creation and the drawing calls matter here. */
public class DVBBufferedImage extends BufferedImage {
    public DVBBufferedImage(int width, int height) { super(width, height, TYPE_INT_ARGB); }

    public Graphics getGraphics() { return super.getGraphics(); }
}
