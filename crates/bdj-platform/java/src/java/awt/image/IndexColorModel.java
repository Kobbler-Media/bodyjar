package java.awt.image;

/** Pixels that pick a colour from a table. */
public class IndexColorModel extends ColorModel {
    private final int[] rgb;
    private final int size;
    private final int transparent;

    public IndexColorModel(int bits, int size, byte[] r, byte[] g, byte[] b) {
        this(bits, table(bits, size, r, g, b, null), size, OPAQUE, -1, transferType(bits));
    }

    public IndexColorModel(int bits, int size, byte[] r, byte[] g, byte[] b, int trans) {
        this(bits, clear(table(bits, size, r, g, b, null), size, trans), size, trans);
    }

    public IndexColorModel(int bits, int size, byte[] r, byte[] g, byte[] b, byte[] a) {
        this(bits, table(bits, size, r, g, b, a), size, -1);
    }

    public IndexColorModel(int bits, int size, byte[] cmap, int start, boolean hasalpha) {
        this(bits, size, cmap, start, hasalpha, -1);
    }

    public IndexColorModel(int bits, int size, byte[] cmap, int start, boolean hasalpha, int trans) {
        this(bits, clear(table(bits, size, cmap, start, hasalpha), size, trans), size, trans);
    }

    public IndexColorModel(int bits, int size, int[] cmap, int start, boolean hasalpha, int trans, int transferType) {
        this(bits, clear(table(bits, size, cmap, start, hasalpha), size, trans), size, trans, transferType);
    }

    private IndexColorModel(int bits, int[] rgb, int size, int trans) {
        this(bits, rgb, size, trans, transferType(bits));
    }

    private IndexColorModel(int bits, int[] rgb, int size, int trans, int transferType) {
        this(bits, rgb, size, transparency(rgb, size), trans >= 0 && trans < size ? trans : firstClear(rgb, size),
            transferType);
    }

    private IndexColorModel(int bits, int[] rgb, int size, int transparency, int transparent, int transferType) {
        super(bits, transparency == OPAQUE ? new int[] {8, 8, 8} : new int[] {8, 8, 8, 8}, transparency, transferType);
        if (transferType != BYTE && transferType != USHORT) {
            throw new IllegalArgumentException("transferType must be either DataBuffer.TYPE_BYTE or DataBuffer.TYPE_USHORT");
        }
        this.rgb = rgb;
        this.size = size;
        this.transparent = transparent;
    }

    /** Every pixel value has an entry, those past the given colours an empty one. */
    private static int[] table(int bits, int size) {
        if (bits < 1 || bits > 16) throw new IllegalArgumentException("Number of bits must be between 1 and 16.");
        if (size < 1) throw new IllegalArgumentException("Map size (" + size + ") must be >= 1");
        return new int[Math.max(size, 1 << bits)];
    }

    private static int[] table(int bits, int size, byte[] r, byte[] g, byte[] b, byte[] a) {
        int[] out = table(bits, size);
        for (int i = 0; i < size; i++) {
            out[i] = (a == null ? 0xFF : a[i] & 0xFF) << 24 | (r[i] & 0xFF) << 16 | (g[i] & 0xFF) << 8 | b[i] & 0xFF;
        }
        return out;
    }

    private static int[] table(int bits, int size, byte[] cmap, int start, boolean hasalpha) {
        int[] out = table(bits, size);
        for (int i = 0, at = start; i < size; i++) {
            out[i] = (cmap[at++] & 0xFF) << 16 | (cmap[at++] & 0xFF) << 8 | cmap[at++] & 0xFF;
            out[i] |= (hasalpha ? cmap[at++] & 0xFF : 0xFF) << 24;
        }
        return out;
    }

    private static int[] table(int bits, int size, int[] cmap, int start, boolean hasalpha) {
        int[] out = table(bits, size);
        for (int i = 0; i < size; i++) out[i] = hasalpha ? cmap[start + i] : cmap[start + i] | 0xFF000000;
        return out;
    }

    private static int[] clear(int[] rgb, int size, int trans) {
        if (trans >= 0 && trans < size) rgb[trans] &= 0xFFFFFF;
        return rgb;
    }

    private static int transparency(int[] rgb, int size) {
        int out = OPAQUE;
        for (int i = 0; i < size; i++) {
            int alpha = rgb[i] >>> 24;
            if (alpha == 0) out = BITMASK;
            else if (alpha != 0xFF) return TRANSLUCENT;
        }
        return out;
    }

    private static int firstClear(int[] rgb, int size) {
        for (int i = 0; i < size; i++) {
            if (rgb[i] >>> 24 == 0) return i;
        }
        return -1;
    }

    public final int getMapSize() {
        return size;
    }

    public final int getTransparentPixel() {
        return transparent;
    }

    private void copy(byte[] out, int shift) {
        for (int i = 0; i < size; i++) out[i] = (byte) (rgb[i] >>> shift);
    }

    public final void getReds(byte[] r) {
        copy(r, 16);
    }

    public final void getGreens(byte[] g) {
        copy(g, 8);
    }

    public final void getBlues(byte[] b) {
        copy(b, 0);
    }

    public final void getAlphas(byte[] a) {
        copy(a, 24);
    }

    public final void getRGBs(int[] out) {
        System.arraycopy(rgb, 0, out, 0, size);
    }

    /** Only as many low bits as pixels have count. */
    private int entry(int pixel) {
        return rgb[pixel & (1 << pixel_bits) - 1];
    }

    public final int getRed(int pixel) {
        return entry(pixel) >> 16 & 0xFF;
    }

    public final int getGreen(int pixel) {
        return entry(pixel) >> 8 & 0xFF;
    }

    public final int getBlue(int pixel) {
        return entry(pixel) & 0xFF;
    }

    public final int getAlpha(int pixel) {
        return entry(pixel) >>> 24;
    }

    public final int getRGB(int pixel) {
        return entry(pixel);
    }

    public int[] getComponents(int pixel, int[] components, int offset) {
        int[] out = components == null ? new int[offset + getNumComponents()] : components;
        out[offset] = getRed(pixel);
        out[offset + 1] = getGreen(pixel);
        out[offset + 2] = getBlue(pixel);
        if (hasAlpha()) out[offset + 3] = getAlpha(pixel);
        return out;
    }

    public int[] getComponents(Object pixel, int[] components, int offset) {
        return getComponents(value(pixel), components, offset);
    }

    public int getDataElement(int[] c, int offset) {
        int alpha = hasAlpha() ? c[offset + 3] : 0xFF;
        return ImageHost.nearest(rgb, size, alpha << 24 | c[offset] << 16 | c[offset + 1] << 8 | c[offset + 2]);
    }

    public Object getDataElements(int argb, Object pixel) {
        return array(ImageHost.nearest(rgb, size, argb), pixel);
    }

    public Object getDataElements(int[] components, int offset, Object pixel) {
        return array(getDataElement(components, offset), pixel);
    }

    public boolean isValid() {
        return true;
    }

    public boolean isValid(int pixel) {
        return pixel >= 0 && pixel < size;
    }

    public boolean equals(Object o) {
        if (!(o instanceof IndexColorModel) || !super.equals(o)) return false;
        IndexColorModel m = (IndexColorModel) o;
        if (m.size != size || m.transparent != transparent) return false;
        for (int i = 0; i < size; i++) {
            if (m.rgb[i] != rgb[i]) return false;
        }
        return true;
    }

    public int hashCode() {
        int out = super.hashCode();
        for (int i = 0; i < size; i++) out = out * 31 + rgb[i];
        return out;
    }

    public void finalize() {}

    public String toString() {
        return "IndexColorModel: #pixelBits = " + pixel_bits + " numComponents = " + getNumComponents() + " transparency = "
            + getTransparency() + " transIndex   = " + transparent + " has alpha = " + hasAlpha() + " isAlphaPre = false";
    }
}
