package java.awt.image;

import java.awt.Image;
import java.util.Hashtable;

/** Fills an image with what a producer makes, for as long as it makes any. */
final class ImageCollector implements ImageConsumer {
    private final ImageProducer producer;
    private final BufferedImage image;
    private boolean shown;

    private ImageCollector(ImageProducer producer, BufferedImage image) {
        this.producer = producer;
        this.image = image;
    }

    static Image collect(ImageProducer producer) {
        BufferedImage image = ImageHost.empty();
        producer.startProduction(new ImageCollector(producer, image));
        return image;
    }

    public void setDimensions(int width, int height) {
        ImageHost.allocate(image, width, height);
    }

    public void setProperties(Hashtable properties) {}

    public void setColorModel(ColorModel model) {}

    public void setHints(int hints) {}

    public void setPixels(int x, int y, int w, int h, ColorModel model, byte[] pixels, int offset, int scan) {
        put(x, y, w, h, Rows.argb(w, h, model, pixels, offset, scan));
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, int[] pixels, int offset, int scan) {
        put(x, y, w, h, Rows.argb(w, h, model, pixels, offset, scan));
    }

    private void put(int x, int y, int w, int h, int[] argb) {
        if (w > 0 && h > 0) image.setRGB(x, y, w, h, argb, 0, w);
    }

    public void imageComplete(int status) {
        if (status == SINGLEFRAMEDONE && !shown) ImageHost.watch(image);
        if (shown) tell(status == SINGLEFRAMEDONE ? ImageObserver.FRAMEBITS : ImageObserver.ALLBITS);
        shown = true;
        if (status != SINGLEFRAMEDONE) producer.removeConsumer(this);
    }

    /** Those who drew the image and want to hear of the next picture. */
    private void tell(int flags) {
        Object[] all = ImageHost.watchers(image);
        for (int i = 0; all != null && i < all.length; i++) {
            ImageObserver o = (ImageObserver) all[i];
            if (!o.imageUpdate(image, flags, 0, 0, image.getWidth(), image.getHeight())) ImageHost.unwatch(image, o);
        }
    }
}
