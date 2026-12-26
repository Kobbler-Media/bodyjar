package java.awt.image;

import java.util.Hashtable;

/** Scales by repeating or leaving out pixels. */
public class ReplicateScaleFilter extends ImageFilter {
    protected int srcWidth;
    protected int srcHeight;
    protected int destWidth;
    protected int destHeight;
    /** The source line of each line and the source column of each column; an end mark follows. */
    protected int[] srcrows;
    protected int[] srccols;
    protected Object outpixbuf;

    public ReplicateScaleFilter(int width, int height) {
        if (width == 0 || height == 0) {
            throw new IllegalArgumentException("Width (" + width + ") and height (" + height + ") must be non-zero");
        }
        destWidth = width;
        destHeight = height;
    }

    public void setProperties(Hashtable props) {
        Hashtable out = (Hashtable) props.clone();
        String size = destWidth + "x" + destHeight, before = (String) out.get("rescale");
        out.put("rescale", before == null ? size : before + ", " + size);
        super.setProperties(out);
    }

    /** A negative size follows from the other one. */
    public void setDimensions(int w, int h) {
        srcWidth = w;
        srcHeight = h;
        if (destWidth < 0 && destHeight < 0) {
            destWidth = srcWidth;
            destHeight = srcHeight;
        } else if (destWidth < 0) {
            destWidth = srcWidth * destHeight / srcHeight;
        } else if (destHeight < 0) {
            destHeight = srcHeight * destWidth / srcWidth;
        }
        consumer.setDimensions(destWidth, destHeight);
    }

    private static int[] origins(int from, int to) {
        int[] out = new int[to + 1];
        for (int i = 0; i < to; i++) out[i] = (2 * i * from + from) / (2 * to);
        out[to] = from;
        return out;
    }

    private static int first(int[] origins, int at) {
        int i = 0;
        while (i < origins.length - 1 && origins[i] < at) i++;
        return i;
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, byte[] pixels, int off, int scansize) {
        if (!(outpixbuf instanceof byte[])) outpixbuf = new byte[destWidth];
        scale(x, y, w, h, model, pixels, off, scansize);
    }

    public void setPixels(int x, int y, int w, int h, ColorModel model, int[] pixels, int off, int scansize) {
        if (!(outpixbuf instanceof int[])) outpixbuf = new int[destWidth];
        scale(x, y, w, h, model, pixels, off, scansize);
    }

    private void scale(int x, int y, int w, int h, ColorModel model, Object pixels, int off, int scansize) {
        if (srcrows == null) {
            srcrows = origins(srcHeight, destHeight);
            srccols = origins(srcWidth, destWidth);
        }
        int left = first(srccols, x), right = first(srccols, x + w);
        if (right <= left) return;
        for (int dy = first(srcrows, y); dy < destHeight && srcrows[dy] < y + h; dy++) {
            int line = off + (srcrows[dy] - y) * scansize - x;
            if (pixels instanceof byte[]) {
                byte[] out = (byte[]) outpixbuf;
                for (int dx = left; dx < right; dx++) out[dx] = ((byte[]) pixels)[line + srccols[dx]];
                consumer.setPixels(left, dy, right - left, 1, model, out, left, destWidth);
            } else {
                int[] out = (int[]) outpixbuf;
                for (int dx = left; dx < right; dx++) out[dx] = ((int[]) pixels)[line + srccols[dx]];
                consumer.setPixels(left, dy, right - left, 1, model, out, left, destWidth);
            }
        }
    }
}
