package java.awt.image;

/** Changes the colour of single pixels. */
public abstract class RGBImageFilter extends ImageFilter {
    protected ColorModel origmodel;
    protected ColorModel newmodel;
    /** Whether the colour does not depend on the place, so that filtering a colour table is enough. */
    protected boolean canFilterIndexColorModel;

    public RGBImageFilter() {}

    public abstract int filterRGB(int x, int y, int rgb);

    public void setColorModel(ColorModel model) {
        if (canFilterIndexColorModel && model instanceof IndexColorModel) {
            ColorModel filtered = filterIndexColorModel((IndexColorModel) model);
            substituteColorModel(model, filtered);
            consumer.setColorModel(filtered);
        } else {
            consumer.setColorModel(ColorModel.getRGBdefault());
        }
    }

    public void substituteColorModel(ColorModel oldcm, ColorModel newcm) {
        origmodel = oldcm;
        newmodel = newcm;
    }

    public IndexColorModel filterIndexColorModel(IndexColorModel icm) {
        int[] colors = new int[icm.getMapSize()];
        icm.getRGBs(colors);
        for (int i = 0; i < colors.length; i++) colors[i] = filterRGB(-1, -1, colors[i]);
        return new IndexColorModel(icm.getPixelSize(), colors.length, colors, 0, true, -1, icm.getTransferType());
    }

    public void filterRGBPixels(int x, int y, int w, int h, int[] pixels, int off, int scansize) {
        for (int j = 0; j < h; j++) {
            for (int i = 0; i < w; i++) {
                int at = off + j * scansize + i;
                pixels[at] = filterRGB(x + i, y + j, pixels[at]);
            }
        }
        consumer.setPixels(x, y, w, h, ColorModel.getRGBdefault(), pixels, off, scansize);
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, byte[] pixels, int off, int scansize) {
        if (model == origmodel) consumer.setPixels(x, y, w, h, newmodel, pixels, off, scansize);
        else rows(x, y, w, h, Rows.argb(w, h, model, pixels, off, scansize));
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, int[] pixels, int off, int scansize) {
        if (model == origmodel) consumer.setPixels(x, y, w, h, newmodel, pixels, off, scansize);
        else rows(x, y, w, h, Rows.argb(w, h, model, pixels, off, scansize));
    }

    /** One line at a time, as subclasses that keep state expect. */
    private void rows(int x, int y, int w, int h, int[] argb) {
        int[] line = new int[w];
        for (int j = 0; j < h; j++) {
            System.arraycopy(argb, j * w, line, 0, w);
            filterRGBPixels(x, y + j, w, 1, line, 0, w);
        }
    }
}
