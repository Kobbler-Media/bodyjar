package java.awt.image;

import java.awt.Image;
import java.util.Hashtable;

/** Copies part of an image into an array. */
public class PixelGrabber implements ImageConsumer {
    private static final int GRABBED = ImageObserver.FRAMEBITS | ImageObserver.ALLBITS;
    private static final int FAILED = ImageObserver.ERROR | ImageObserver.ABORT;

    private final ImageProducer producer;
    private final int x;
    private final int y;
    /** -1 until the producer tells the size of the rest. */
    private int width;
    private int height;
    private ColorModel model;
    private byte[] bytes;
    private int[] ints;
    private int offset;
    private int scan;
    private boolean grabbing;
    private int flags;

    public PixelGrabber(Image img, int x, int y, int w, int h, int[] pix, int off, int scansize) {
        this(img.getSource(), x, y, w, h, pix, off, scansize);
    }

    public PixelGrabber(ImageProducer ip, int x, int y, int w, int h, int[] pix, int off, int scansize) {
        producer = ip;
        this.x = x;
        this.y = y;
        width = w;
        height = h;
        ints = pix;
        offset = off;
        scan = scansize;
        model = ColorModel.getRGBdefault();
    }

    /** Keeps the image's own kind of pixels unless forceRGB. */
    public PixelGrabber(Image img, int x, int y, int w, int h, boolean forceRGB) {
        producer = img.getSource();
        this.x = x;
        this.y = y;
        width = w;
        height = h;
        if (forceRGB) model = ColorModel.getRGBdefault();
    }

    public synchronized void startGrabbing() {
        if ((flags & (GRABBED | FAILED)) == 0 && !grabbing) {
            grabbing = true;
            flags = 0;
            producer.startProduction(this);
        }
    }

    public synchronized void abortGrabbing() {
        imageComplete(IMAGEABORTED);
    }

    public boolean grabPixels() throws InterruptedException {
        return grabPixels(0);
    }

    public synchronized boolean grabPixels(long ms) throws InterruptedException {
        long end = System.currentTimeMillis() + ms;
        startGrabbing();
        while (grabbing) {
            long left = ms == 0 ? 0 : end - System.currentTimeMillis();
            if (ms != 0 && left <= 0) break;
            wait(left);
        }
        return (flags & GRABBED) != 0;
    }

    public synchronized int getStatus() {
        return flags;
    }

    public synchronized int status() {
        return getStatus();
    }

    public synchronized int getWidth() {
        return width < 0 ? -1 : width;
    }

    public synchronized int getHeight() {
        return height < 0 ? -1 : height;
    }

    /** An int[] or a byte[], or null before the size is known. */
    public synchronized Object getPixels() {
        return bytes == null ? (Object) ints : bytes;
    }

    public synchronized ColorModel getColorModel() {
        return model;
    }

    public void setDimensions(int w, int h) {
        if (width < 0) width = w - x;
        if (height < 0) height = h - y;
        if (width <= 0 || height <= 0) imageComplete(STATICIMAGEDONE);
        else if (ints == null && model == ColorModel.getRGBdefault()) ints = room();
        flags |= ImageObserver.WIDTH | ImageObserver.HEIGHT;
    }

    private int[] room() {
        offset = 0;
        scan = width;
        return new int[width * height];
    }

    public void setHints(int hints) {}

    public void setProperties(Hashtable props) {}

    /** What pixels are decides. */
    public void setColorModel(ColorModel model) {}

    public void setPixels(int sx, int sy, int w, int h, ColorModel from, byte[] pixels, int off, int scansize) {
        if (ints == null && bytes == null) {
            model = from;
            bytes = new byte[width * height];
            offset = 0;
            scan = width;
        }
        if (bytes != null && model == from) copy(sx, sy, w, h, pixels, off, scansize, bytes);
        else copy(sx, sy, w, h, Rows.argb(w, h, from, pixels, off, scansize), 0, w, colours());
    }

    public void setPixels(int sx, int sy, int w, int h, ColorModel from, int[] pixels, int off, int scansize) {
        if (ints == null && bytes == null) {
            model = from;
            ints = room();
        }
        if (ints != null && model == from) copy(sx, sy, w, h, pixels, off, scansize, ints);
        else copy(sx, sy, w, h, Rows.argb(w, h, from, pixels, off, scansize), 0, w, colours());
    }

    /** What was grabbed so far as default RGB, once different kinds of pixels have to live together. */
    private int[] colours() {
        ColorModel standard = ColorModel.getRGBdefault();
        if (model == standard) return ints;
        ints = bytes != null ? Rows.argb(width, height, model, bytes, 0, width)
            : Rows.argb(width, height, model, ints, 0, width);
        bytes = null;
        model = standard;
        return ints;
    }

    private void copy(int sx, int sy, int w, int h, Object from, int off, int scansize, Object to) {
        int left = Math.max(sx, x), top = Math.max(sy, y);
        int count = Math.min(sx + w, x + width) - left;
        for (int row = top; count > 0 && row < Math.min(sy + h, y + height); row++) {
            System.arraycopy(from, off + (row - sy) * scansize + left - sx, to, offset + (row - y) * scan + left - x, count);
        }
        flags |= ImageObserver.SOMEBITS;
    }

    public synchronized void imageComplete(int status) {
        grabbing = false;
        switch (status) {
            case IMAGEERROR: flags |= FAILED; break;
            case IMAGEABORTED: flags |= ImageObserver.ABORT; break;
            case STATICIMAGEDONE: flags |= ImageObserver.ALLBITS; break;
            case SINGLEFRAMEDONE: flags |= ImageObserver.FRAMEBITS; break;
            default:
        }
        producer.removeConsumer(this);
        notifyAll();
    }
}
