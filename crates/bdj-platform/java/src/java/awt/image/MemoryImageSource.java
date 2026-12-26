package java.awt.image;

import java.util.Hashtable;

/** Produces an image from an array, again and again if it is animated. */
public class MemoryImageSource implements ImageProducer {
    private static final int WHOLE = ImageConsumer.TOPDOWNLEFTRIGHT | ImageConsumer.COMPLETESCANLINES;

    private final int width;
    private final int height;
    private final Hashtable properties;
    private ColorModel model;
    /** An int[] or a byte[]. */
    private Object pixels;
    private int offset;
    private int scan;
    private ImageConsumer[] consumers = {};
    private boolean animated;
    private boolean fullUpdates;

    public MemoryImageSource(int w, int h, ColorModel cm, byte[] pix, int off, int scan) {
        this(w, h, cm, (Object) pix, off, scan, null);
    }

    public MemoryImageSource(int w, int h, ColorModel cm, byte[] pix, int off, int scan, Hashtable props) {
        this(w, h, cm, (Object) pix, off, scan, props);
    }

    public MemoryImageSource(int w, int h, ColorModel cm, int[] pix, int off, int scan) {
        this(w, h, cm, (Object) pix, off, scan, null);
    }

    public MemoryImageSource(int w, int h, ColorModel cm, int[] pix, int off, int scan, Hashtable props) {
        this(w, h, cm, (Object) pix, off, scan, props);
    }

    public MemoryImageSource(int w, int h, int[] pix, int off, int scan) {
        this(w, h, ColorModel.getRGBdefault(), (Object) pix, off, scan, null);
    }

    public MemoryImageSource(int w, int h, int[] pix, int off, int scan, Hashtable props) {
        this(w, h, ColorModel.getRGBdefault(), (Object) pix, off, scan, props);
    }

    private MemoryImageSource(int w, int h, ColorModel cm, Object pix, int off, int scan, Hashtable props) {
        width = w;
        height = h;
        model = cm;
        pixels = pix;
        offset = off;
        this.scan = scan;
        properties = props == null ? new Hashtable() : props;
    }

    private int indexOf(ImageConsumer consumer) {
        for (int i = 0; i < consumers.length; i++) {
            if (consumers[i] == consumer) return i;
        }
        return -1;
    }

    public synchronized boolean isConsumer(ImageConsumer consumer) {
        return indexOf(consumer) >= 0;
    }

    public synchronized void removeConsumer(ImageConsumer consumer) {
        int at = indexOf(consumer);
        if (at < 0) return;
        ImageConsumer[] left = new ImageConsumer[consumers.length - 1];
        System.arraycopy(consumers, 0, left, 0, at);
        System.arraycopy(consumers, at + 1, left, at, left.length - at);
        consumers = left;
    }

    public synchronized void addConsumer(ImageConsumer consumer) {
        if (isConsumer(consumer)) return;
        ImageConsumer[] more = new ImageConsumer[consumers.length + 1];
        System.arraycopy(consumers, 0, more, 0, consumers.length);
        more[consumers.length] = consumer;
        consumers = more;
        begin(consumer);
        send(consumer, 0, 0, width, height);
        if (isConsumer(consumer)) finish(consumer);
    }

    private void begin(ImageConsumer consumer) {
        if (isConsumer(consumer)) consumer.setDimensions(width, height);
        if (isConsumer(consumer)) consumer.setProperties(properties);
        if (isConsumer(consumer)) consumer.setColorModel(model);
        if (!isConsumer(consumer)) return;
        if (!animated) consumer.setHints(WHOLE | ImageConsumer.SINGLEPASS | ImageConsumer.SINGLEFRAME);
        else consumer.setHints(fullUpdates ? WHOLE : ImageConsumer.RANDOMPIXELORDER);
    }

    private void send(ImageConsumer consumer, int x, int y, int w, int h) {
        if (!isConsumer(consumer)) return;
        int at = offset + scan * y + x;
        if (pixels instanceof byte[]) consumer.setPixels(x, y, w, h, model, (byte[]) pixels, at, scan);
        else consumer.setPixels(x, y, w, h, model, (int[]) pixels, at, scan);
    }

    private void finish(ImageConsumer consumer) {
        if (animated) {
            consumer.imageComplete(ImageConsumer.SINGLEFRAMEDONE);
            return;
        }
        consumer.imageComplete(ImageConsumer.STATICIMAGEDONE);
        // A consumer that has what it wants takes itself off the list.
        if (isConsumer(consumer)) {
            consumer.imageComplete(ImageConsumer.IMAGEERROR);
            removeConsumer(consumer);
        }
    }

    public void startProduction(ImageConsumer consumer) {
        addConsumer(consumer);
    }

    /** Everything is sent from the top left already. */
    public void requestTopDownLeftRightResend(ImageConsumer consumer) {}

    public synchronized void setAnimated(boolean animated) {
        this.animated = animated;
        if (animated) return;
        ImageConsumer[] all = consumers;
        for (int i = 0; i < all.length; i++) finish(all[i]);
    }

    public synchronized void setFullBufferUpdates(boolean full) {
        if (fullUpdates == full) return;
        fullUpdates = full;
        for (int i = 0; animated && i < consumers.length; i++) {
            consumers[i].setHints(full ? WHOLE : ImageConsumer.RANDOMPIXELORDER);
        }
    }

    public void newPixels() {
        newPixels(0, 0, width, height, true);
    }

    public synchronized void newPixels(int x, int y, int w, int h) {
        newPixels(x, y, w, h, true);
    }

    public synchronized void newPixels(int x, int y, int w, int h, boolean framenotify) {
        if (!animated) return;
        int left = fullUpdates ? 0 : Math.max(x, 0), top = fullUpdates ? 0 : Math.max(y, 0);
        int right = fullUpdates ? width : Math.min(x + w, width), bottom = fullUpdates ? height : Math.min(y + h, height);
        boolean empty = right <= left || bottom <= top;
        if (empty && !framenotify) return;
        ImageConsumer[] all = consumers;
        for (int i = 0; i < all.length; i++) {
            if (!empty) send(all[i], left, top, right - left, bottom - top);
            if (framenotify && isConsumer(all[i])) all[i].imageComplete(ImageConsumer.SINGLEFRAMEDONE);
        }
    }

    public synchronized void newPixels(byte[] newpix, ColorModel newmodel, int offset, int scansize) {
        replace(newpix, newmodel, offset, scansize);
    }

    public synchronized void newPixels(int[] newpix, ColorModel newmodel, int offset, int scansize) {
        replace(newpix, newmodel, offset, scansize);
    }

    private void replace(Object newpix, ColorModel newmodel, int offset, int scansize) {
        pixels = newpix;
        model = newmodel;
        this.offset = offset;
        scan = scansize;
        newPixels();
    }
}
