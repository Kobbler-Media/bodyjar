package java.awt.image;

/** Pixels a producer hands over, as ARGB. */
final class Rows {
    private Rows() {}

    static int[] argb(int w, int h, ColorModel model, byte[] pixels, int offset, int scan) {
        int[] out = new int[w * h];
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) out[y * w + x] = model.getRGB(pixels[offset + y * scan + x] & 0xFF);
        }
        return out;
    }

    static int[] argb(int w, int h, ColorModel model, int[] pixels, int offset, int scan) {
        int[] out = new int[w * h];
        boolean same = model == ColorModel.getRGBdefault();
        for (int y = 0; y < h; y++) {
            int from = offset + y * scan;
            if (same) System.arraycopy(pixels, from, out, y * w, w);
            else for (int x = 0; x < w; x++) out[y * w + x] = model.getRGB(pixels[from + x]);
        }
        return out;
    }
}
