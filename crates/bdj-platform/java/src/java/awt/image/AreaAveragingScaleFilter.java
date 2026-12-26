package java.awt.image;

/** Scales by averaging the pixels each new pixel covers. */
public class AreaAveragingScaleFilter extends ReplicateScaleFilter {
    private static final int NEEDED = TOPDOWNLEFTRIGHT | COMPLETESCANLINES;

    /** Whether lines come in order, so that a picture is complete with its last line. */
    private boolean ordered;
    private int[] picture;

    public AreaAveragingScaleFilter(int width, int height) {
        super(width, height);
    }

    public void setHints(int hints) {
        ordered = (hints & NEEDED) == NEEDED;
        super.setHints(hints);
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, byte[] pixels, int off, int scansize) {
        if (ordered) keep(x, y, w, h, Rows.argb(w, h, model, pixels, off, scansize));
        else super.setPixels(x, y, w, h, model, pixels, off, scansize);
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, int[] pixels, int off, int scansize) {
        if (ordered) keep(x, y, w, h, Rows.argb(w, h, model, pixels, off, scansize));
        else super.setPixels(x, y, w, h, model, pixels, off, scansize);
    }

    private void keep(int x, int y, int w, int h, int[] argb) {
        if (picture == null) picture = new int[srcWidth * srcHeight];
        for (int j = 0; j < h; j++) System.arraycopy(argb, j * w, picture, (y + j) * srcWidth + x, w);
        if (y + h < srcHeight || x + w < srcWidth) return;
        int[] out = ImageHost.average(picture, srcWidth, srcHeight, destWidth, destHeight);
        consumer.setPixels(0, 0, destWidth, destHeight, ColorModel.getRGBdefault(), out, 0, destWidth);
    }
}
