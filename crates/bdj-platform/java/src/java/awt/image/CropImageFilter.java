package java.awt.image;

import java.awt.Rectangle;
import java.util.Hashtable;

/** Cuts a rectangle out of an image. */
public class CropImageFilter extends ImageFilter {
    private final Rectangle crop;

    public CropImageFilter(int x, int y, int w, int h) {
        crop = new Rectangle(x, y, w, h);
    }

    public void setProperties(Hashtable props) {
        Hashtable out = (Hashtable) props.clone();
        out.put("croprect", new Rectangle(crop));
        super.setProperties(out);
    }

    public void setDimensions(int w, int h) {
        consumer.setDimensions(crop.width, crop.height);
    }

    private Rectangle part(int x, int y, int w, int h) {
        return crop.intersection(new Rectangle(x, y, w, h));
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, byte[] pixels, int off, int scansize) {
        Rectangle r = part(x, y, w, h);
        if (r.isEmpty()) return;
        consumer.setPixels(r.x - crop.x, r.y - crop.y, r.width, r.height, model, pixels,
            off + (r.y - y) * scansize + r.x - x, scansize);
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, int[] pixels, int off, int scansize) {
        Rectangle r = part(x, y, w, h);
        if (r.isEmpty()) return;
        consumer.setPixels(r.x - crop.x, r.y - crop.y, r.width, r.height, model, pixels,
            off + (r.y - y) * scansize + r.x - x, scansize);
    }
}
