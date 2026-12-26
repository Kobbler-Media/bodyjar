package java.awt.image;

/** Pixels whose components are runs of bits. */
public abstract class PackedColorModel extends ColorModel {
    private final int[] masks;

    PackedColorModel(int bits, int[] masks, int transparency) {
        super(bits, sizes(masks), transparency, transferType(bits));
        this.masks = masks;
    }

    private static int[] sizes(int[] masks) {
        int[] out = new int[masks.length];
        for (int i = 0; i < masks.length; i++) {
            for (int left = masks[i]; left != 0; left &= left - 1) out[i]++;
        }
        return out;
    }

    public final int getMask(int component) {
        return masks[component];
    }

    public final int[] getMasks() {
        return (int[]) masks.clone();
    }

    final int shift(int component) {
        int shift = 0;
        while (shift < 31 && (masks[component] >>> shift & 1) == 0) shift++;
        return shift;
    }

    final int component(int pixel, int component) {
        return (pixel & masks[component]) >>> shift(component);
    }

    public boolean equals(Object o) {
        if (!(o instanceof PackedColorModel) || !super.equals(o)) return false;
        for (int i = 0; i < masks.length; i++) {
            if (((PackedColorModel) o).masks[i] != masks[i]) return false;
        }
        return true;
    }

    public int hashCode() {
        return super.hashCode() ^ masks[0];
    }
}
