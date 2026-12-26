package java.awt.image;

import java.awt.Image;

/** Produces the pixels of a finished image. */
final class ImageSource implements ImageProducer {
    private final Image image;

    private ImageSource(Image image) {
        this.image = image;
    }

    static ImageProducer of(Image image) {
        return new ImageSource(image);
    }

    public void addConsumer(ImageConsumer consumer) {
        startProduction(consumer);
    }

    public boolean isConsumer(ImageConsumer consumer) {
        return false;
    }

    public void removeConsumer(ImageConsumer consumer) {}

    public void requestTopDownLeftRightResend(ImageConsumer consumer) {
        startProduction(consumer);
    }

    public void startProduction(ImageConsumer consumer) {
        if (consumer == null) return;
        int[] pixels = ImageHost.read(image);
        if (pixels == null) {
            consumer.imageComplete(ImageConsumer.IMAGEERROR);
            return;
        }
        int w = image.getWidth(null), h = image.getHeight(null);
        ColorModel model = ColorModel.getRGBdefault();
        consumer.setDimensions(w, h);
        consumer.setColorModel(model);
        consumer.setHints(ImageConsumer.TOPDOWNLEFTRIGHT | ImageConsumer.COMPLETESCANLINES | ImageConsumer.SINGLEPASS
            | ImageConsumer.SINGLEFRAME);
        consumer.setPixels(0, 0, w, h, model, pixels, 0, w);
        consumer.imageComplete(ImageConsumer.STATICIMAGEDONE);
    }
}
