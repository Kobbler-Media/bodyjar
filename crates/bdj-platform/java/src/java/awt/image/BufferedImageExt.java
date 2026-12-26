package java.awt.image;

import java.awt.Image;
import java.util.Vector;

/** Members of BufferedImage. */
final class BufferedImageExt {
    private static final int CUBE = 6;

    private BufferedImageExt() {}

    static void init(BufferedImage self, int width, int height, int type) {
        IndexColorModel palette = type == BufferedImage.TYPE_BYTE_BINARY ? blackAndWhite()
            : type == BufferedImage.TYPE_BYTE_INDEXED ? cube() : null;
        init(self, width, height, type, palette);
    }

    static void init(BufferedImage self, int width, int height, int type, IndexColorModel palette) {
        if (type < BufferedImage.TYPE_INT_RGB || type > BufferedImage.TYPE_BYTE_INDEXED) {
            throw new IllegalArgumentException("Unknown image type " + type);
        }
        int[] colors = null;
        if (palette != null) {
            boolean binary = type == BufferedImage.TYPE_BYTE_BINARY;
            if (!binary && type != BufferedImage.TYPE_BYTE_INDEXED) {
                throw new IllegalArgumentException("Invalid image type (" + type
                    + ").  Image type must be either TYPE_BYTE_BINARY or  TYPE_BYTE_INDEXED");
            }
            if (binary && palette.getMapSize() > 16) {
                throw new IllegalArgumentException("Color map for TYPE_BYTE_BINARY must have no more than 16 entries");
            }
            colors = new int[palette.getMapSize()];
            palette.getRGBs(colors);
        }
        self.colorModel = palette;
        self.allocate(width, height, type, colors);
    }

    private static IndexColorModel blackAndWhite() {
        return new IndexColorModel(1, 2, new int[] {0, 0xFFFFFF}, 0, false, -1, ColorModel.BYTE);
    }

    /** Six steps of each colour, then greys. */
    private static IndexColorModel cube() {
        int[] colors = new int[256];
        int n = 0;
        for (int r = 0; r < CUBE; r++) {
            for (int g = 0; g < CUBE; g++) {
                for (int b = 0; b < CUBE; b++) colors[n++] = r * 51 << 16 | g * 51 << 8 | b * 51;
            }
        }
        for (int grey = 18; n < colors.length; grey += 6) colors[n++] = grey << 16 | grey << 8 | grey;
        return new IndexColorModel(8, colors.length, colors, 0, false, -1, ColorModel.BYTE);
    }

    /** Models of separate components are left out of the profile; a packed one with the same colours stands in. */
    static synchronized ColorModel getColorModel(BufferedImage self) {
        if (self.colorModel != null) return self.colorModel;
        switch (self.getType()) {
            case BufferedImage.TYPE_INT_RGB:
            case BufferedImage.TYPE_3BYTE_BGR:
            case BufferedImage.TYPE_BYTE_GRAY:
            case BufferedImage.TYPE_USHORT_GRAY: return self.colorModel = new DirectColorModel(24, 0xFF0000, 0xFF00, 0xFF);
            case BufferedImage.TYPE_INT_BGR: return self.colorModel = new DirectColorModel(24, 0xFF, 0xFF00, 0xFF0000);
            case BufferedImage.TYPE_USHORT_565_RGB: return self.colorModel = new DirectColorModel(16, 0xF800, 0x7E0, 0x1F);
            case BufferedImage.TYPE_USHORT_555_RGB: return self.colorModel = new DirectColorModel(15, 0x7C00, 0x3E0, 0x1F);
            default: return ColorModel.getRGBdefault();
        }
    }

    static int getTransparency(BufferedImage self) {
        return self.getColorModel().getTransparency();
    }

    static boolean isAlphaPremultiplied(BufferedImage self) {
        return self.getType() == BufferedImage.TYPE_INT_ARGB_PRE || self.getType() == BufferedImage.TYPE_4BYTE_ABGR_PRE;
    }

    /** Colours are kept unmultiplied whatever the type says. */
    static void coerceData(BufferedImage self, boolean premultiplied) {}

    static int getMinX(BufferedImage self) {
        return 0;
    }

    static int getMinY(BufferedImage self) {
        return 0;
    }

    static Object getProperty(BufferedImage self, String name) {
        if (name == null) throw new NullPointerException("null property name is not allowed");
        return Image.UndefinedProperty;
    }

    static String[] getPropertyNames(BufferedImage self) {
        return null;
    }

    static Vector getSources(BufferedImage self) {
        return null;
    }

    static String toString(BufferedImage self) {
        return "BufferedImage@" + Integer.toHexString(self.hashCode()) + ": type = " + self.getType() + " "
            + self.getColorModel();
    }
}
