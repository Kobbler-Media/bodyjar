package java.awt.image;

import java.util.Hashtable;

/** A producer seen through a filter. */
public class FilteredImageSource implements ImageProducer {
    private final ImageProducer source;
    private final ImageFilter filter;
    /** The filter instance working for each consumer. */
    private final Hashtable working = new Hashtable();

    public FilteredImageSource(ImageProducer orig, ImageFilter imgf) {
        source = orig;
        filter = imgf;
    }

    private synchronized ImageFilter filterFor(ImageConsumer consumer) {
        ImageFilter own = (ImageFilter) working.get(consumer);
        if (own == null) {
            own = filter.getFilterInstance(consumer);
            working.put(consumer, own);
        }
        return own;
    }

    public synchronized boolean isConsumer(ImageConsumer consumer) {
        return working.containsKey(consumer);
    }

    public void addConsumer(ImageConsumer consumer) {
        if (!isConsumer(consumer)) source.addConsumer(filterFor(consumer));
    }

    public void removeConsumer(ImageConsumer consumer) {
        ImageFilter own;
        synchronized (this) {
            own = (ImageFilter) working.remove(consumer);
        }
        if (own != null) source.removeConsumer(own);
    }

    public void startProduction(ImageConsumer consumer) {
        source.startProduction(filterFor(consumer));
    }

    public void requestTopDownLeftRightResend(ImageConsumer consumer) {
        ImageFilter own;
        synchronized (this) {
            own = (ImageFilter) working.get(consumer);
        }
        if (own != null) own.resendTopDownLeftRight(source);
    }
}
