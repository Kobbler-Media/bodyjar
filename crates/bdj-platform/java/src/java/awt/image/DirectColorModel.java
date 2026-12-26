package java.awt.image;

/** Pixels that hold red, green, blue and perhaps alpha. */
public class DirectColorModel extends PackedColorModel {
    private static final int ALPHA = 3;

    public DirectColorModel(int bits, int rmask, int gmask, int bmask) {
        this(bits, rmask, gmask, bmask, 0);
    }

    public DirectColorModel(int bits, int rmask, int gmask, int bmask, int amask) {
        super(bits, amask == 0 ? new int[] {rmask, gmask, bmask} : new int[] {rmask, gmask, bmask, amask},
            amask == 0 ? OPAQUE : (amask >>> 1 & amask) == 0 ? BITMASK : TRANSLUCENT);
    }

    public final int getRedMask() {
        return getMask(0);
    }

    public final int getGreenMask() {
        return getMask(1);
    }

    public final int getBlueMask() {
        return getMask(2);
    }

    public final int getAlphaMask() {
        return hasAlpha() ? getMask(ALPHA) : 0;
    }

    private int eightBits(int pixel, int component) {
        int value = component(pixel, component), bits = getComponentSize(component);
        return bits == 8 ? value : bits == 0 ? 0 : (int) (value * 255.0f / ((1 << bits) - 1) + 0.5f);
    }

    public final int getRed(int pixel) {
        return eightBits(pixel, 0);
    }

    public final int getGreen(int pixel) {
        return eightBits(pixel, 1);
    }

    public final int getBlue(int pixel) {
        return eightBits(pixel, 2);
    }

    public final int getAlpha(int pixel) {
        return hasAlpha() ? eightBits(pixel, ALPHA) : 255;
    }

    public final int getRGB(int pixel) {
        return super.getRGB(pixel);
    }

    public int getRed(Object pixel) {
        return super.getRed(pixel);
    }

    public int getGreen(Object pixel) {
        return super.getGreen(pixel);
    }

    public int getBlue(Object pixel) {
        return super.getBlue(pixel);
    }

    public int getAlpha(Object pixel) {
        return super.getAlpha(pixel);
    }

    public int getRGB(Object pixel) {
        return super.getRGB(pixel);
    }

    public final int[] getComponents(int pixel, int[] components, int offset) {
        int[] out = components == null ? new int[offset + getNumComponents()] : components;
        for (int i = 0; i < getNumComponents(); i++) out[offset + i] = component(pixel, i);
        return out;
    }

    public final int[] getComponents(Object pixel, int[] components, int offset) {
        return getComponents(value(pixel), components, offset);
    }

    public int getDataElement(int[] components, int offset) {
        int out = 0;
        for (int i = 0; i < getNumComponents(); i++) out |= components[offset + i] << shift(i) & getMask(i);
        return out;
    }

    public Object getDataElements(int rgb, Object pixel) {
        int[] components = new int[getNumComponents()];
        for (int i = 0; i < components.length; i++) {
            int value = rgb >>> (i == ALPHA ? 24 : 16 - 8 * i) & 0xFF, bits = getComponentSize(i);
            components[i] = bits == 8 ? value : (int) (value * ((1 << bits) - 1) / 255.0f + 0.5f);
        }
        return getDataElements(components, 0, pixel);
    }

    public Object getDataElements(int[] components, int offset, Object pixel) {
        return array(getDataElement(components, offset), pixel);
    }

    public String toString() {
        return "DirectColorModel: rmask=" + Integer.toHexString(getRedMask()) + " gmask="
            + Integer.toHexString(getGreenMask()) + " bmask=" + Integer.toHexString(getBlueMask()) + " amask="
            + Integer.toHexString(getAlphaMask());
    }
}
