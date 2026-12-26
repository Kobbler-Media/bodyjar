package java.awt.image;

import java.util.Hashtable;

/** Changes what a producer sends to a consumer; this one passes everything on as it is. */
public class ImageFilter implements ImageConsumer, Cloneable {
    protected ImageConsumer consumer;

    public ImageFilter() {}

    public ImageFilter getFilterInstance(ImageConsumer ic) {
        ImageFilter instance = (ImageFilter) clone();
        instance.consumer = ic;
        return instance;
    }

    public void setDimensions(int width, int height) {
        consumer.setDimensions(width, height);
    }

    /** Adds itself to the list of filters the image went through. */
    public void setProperties(Hashtable props) {
        Hashtable out = (Hashtable) props.clone();
        Object before = out.get("filters");
        out.put("filters", before instanceof String ? (String) before + toString() : toString());
        consumer.setProperties(out);
    }

    public void setColorModel(ColorModel model) {
        consumer.setColorModel(model);
    }

    public void setHints(int hints) {
        consumer.setHints(hints);
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, byte[] pixels, int off, int scansize) {
        consumer.setPixels(x, y, w, h, model, pixels, off, scansize);
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, int[] pixels, int off, int scansize) {
        consumer.setPixels(x, y, w, h, model, pixels, off, scansize);
    }

    public void imageComplete(int status) {
        consumer.imageComplete(status);
    }

    public void resendTopDownLeftRight(ImageProducer ip) {
        ip.requestTopDownLeftRightResend(this);
    }

    public Object clone() {
        try {
            return super.clone();
        } catch (Exception e) {
            throw new InternalError();
        }
    }
}
