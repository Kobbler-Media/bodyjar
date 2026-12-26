package java.awt.image;

import java.awt.Transparency;

/** Says what colour a pixel value stands for. */
public abstract class ColorModel implements Transparency {
    static final int BYTE = 0;
    static final int USHORT = 1;
    static final int INT = 3;
    private static final int UNDEFINED = 32;
    private static final int COLORS = 3;

    private static ColorModel standard;

    protected int pixel_bits;
    protected int transferType;

    private final int transparency;
    /** The bits of red, green, blue and alpha; null when only a subclass knows them. */
    private final int[] componentBits;

    public ColorModel(int bits) {
        this(bits, null, TRANSLUCENT, transferType(bits));
    }

    ColorModel(int bits, int[] componentBits, int transparency, int transferType) {
        if (bits < 1) throw new IllegalArgumentException("Number of bits must be > 0");
        pixel_bits = bits;
        this.componentBits = componentBits;
        this.transparency = transparency;
        this.transferType = transferType;
    }

    static int transferType(int bits) {
        return bits <= 8 ? BYTE : bits <= 16 ? USHORT : bits <= 32 ? INT : UNDEFINED;
    }

    public static synchronized ColorModel getRGBdefault() {
        if (standard == null) standard = new DirectColorModel(32, 0xFF0000, 0xFF00, 0xFF, 0xFF000000);
        return standard;
    }

    public abstract int getRed(int pixel);

    public abstract int getGreen(int pixel);

    public abstract int getBlue(int pixel);

    public abstract int getAlpha(int pixel);

    public int getRGB(int pixel) {
        return getAlpha(pixel) << 24 | getRed(pixel) << 16 | getGreen(pixel) << 8 | getBlue(pixel);
    }

    public int getRed(Object pixel) {
        return getRed(value(pixel));
    }

    public int getGreen(Object pixel) {
        return getGreen(value(pixel));
    }

    public int getBlue(Object pixel) {
        return getBlue(value(pixel));
    }

    public int getAlpha(Object pixel) {
        return getAlpha(value(pixel));
    }

    public int getRGB(Object pixel) {
        return getAlpha(pixel) << 24 | getRed(pixel) << 16 | getGreen(pixel) << 8 | getBlue(pixel);
    }

    /** The pixel in an array of the transfer type. */
    int value(Object pixel) {
        switch (transferType) {
            case BYTE: return ((byte[]) pixel)[0] & 0xFF;
            case USHORT: return ((short[]) pixel)[0] & 0xFFFF;
            case INT: return ((int[]) pixel)[0];
            default: throw unsupported();
        }
    }

    /** Puts a pixel into an array of the transfer type, made when none is given. */
    Object array(int pixel, Object out) {
        switch (transferType) {
            case BYTE:
                byte[] bytes = out == null ? new byte[1] : (byte[]) out;
                bytes[0] = (byte) pixel;
                return bytes;
            case USHORT:
                short[] shorts = out == null ? new short[1] : (short[]) out;
                shorts[0] = (short) pixel;
                return shorts;
            case INT:
                int[] ints = out == null ? new int[1] : (int[]) out;
                ints[0] = pixel;
                return ints;
            default: throw unsupported();
        }
    }

    private static UnsupportedOperationException unsupported() {
        return new UnsupportedOperationException("This method is not supported by this color model");
    }

    public int[] getComponents(int pixel, int[] components, int offset) {
        throw unsupported();
    }

    public int[] getComponents(Object pixel, int[] components, int offset) {
        throw unsupported();
    }

    public int getDataElement(int[] components, int offset) {
        throw unsupported();
    }

    public int getDataElement(float[] components, int offset) {
        return getDataElement(getUnnormalizedComponents(components, offset, null, 0), 0);
    }

    public Object getDataElements(int rgb, Object pixel) {
        throw unsupported();
    }

    public Object getDataElements(int[] components, int offset, Object pixel) {
        throw unsupported();
    }

    public Object getDataElements(float[] components, int offset, Object pixel) {
        return getDataElements(getUnnormalizedComponents(components, offset, null, 0), 0, pixel);
    }

    private int highest(int component) {
        if (componentBits == null) throw unsupported();
        return (1 << componentBits[component]) - 1;
    }

    public int[] getUnnormalizedComponents(float[] from, int fromOffset, int[] to, int toOffset) {
        int[] out = to == null ? new int[toOffset + getNumComponents()] : to;
        for (int i = 0; i < getNumComponents(); i++) out[toOffset + i] = (int) (from[fromOffset + i] * highest(i) + 0.5f);
        return out;
    }

    public float[] getNormalizedComponents(int[] from, int fromOffset, float[] to, int toOffset) {
        float[] out = to == null ? new float[toOffset + getNumComponents()] : to;
        for (int i = 0; i < getNumComponents(); i++) out[toOffset + i] = (float) from[fromOffset + i] / highest(i);
        return out;
    }

    public float[] getNormalizedComponents(Object pixel, float[] to, int toOffset) {
        return getNormalizedComponents(getComponents(pixel, null, 0), 0, to, toOffset);
    }

    public int getPixelSize() {
        return pixel_bits;
    }

    public int[] getComponentSize() {
        return componentBits == null ? null : (int[]) componentBits.clone();
    }

    public int getComponentSize(int component) {
        if (componentBits == null) throw new NullPointerException("Number of bits array is null.");
        return componentBits[component];
    }

    public int getNumComponents() {
        return hasAlpha() ? COLORS + 1 : COLORS;
    }

    public int getNumColorComponents() {
        return COLORS;
    }

    public final int getTransferType() {
        return transferType;
    }

    public int getTransparency() {
        return transparency;
    }

    public final boolean hasAlpha() {
        return transparency != OPAQUE;
    }

    public final boolean isAlphaPremultiplied() {
        return false;
    }

    public boolean equals(Object o) {
        if (!(o instanceof ColorModel)) return false;
        ColorModel m = (ColorModel) o;
        if (m.pixel_bits != pixel_bits || m.transparency != transparency) return false;
        if (m.componentBits == null || componentBits == null) return m.componentBits == componentBits;
        if (m.componentBits.length != componentBits.length) return false;
        for (int i = 0; i < componentBits.length; i++) {
            if (m.componentBits[i] != componentBits[i]) return false;
        }
        return true;
    }

    public int hashCode() {
        int out = pixel_bits * 31 + transparency;
        for (int i = 0; componentBits != null && i < componentBits.length; i++) out = out * 31 + componentBits[i];
        return out;
    }

    public void finalize() {}

    public String toString() {
        return "ColorModel: #pixelBits = " + pixel_bits + " numComponents = " + getNumComponents() + " transparency = "
            + transparency + " has alpha = " + hasAlpha() + " isAlphaPre = false";
    }
}
