package java.awt;

import java.awt.image.BufferedImage;
import java.awt.image.ColorModel;
import java.awt.image.DirectColorModel;
import java.util.Locale;

/** Members of the classes that describe the screen. */
final class ScreenExt {
    private ScreenExt() {}

    static BufferedImage createCompatibleImage(GraphicsConfiguration self, int width, int height, int transparency) {
        switch (transparency) {
            case Transparency.OPAQUE: return new BufferedImage(width, height, BufferedImage.TYPE_INT_RGB);
            case Transparency.BITMASK:
            case Transparency.TRANSLUCENT: return new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
            default: throw new IllegalArgumentException("Unknown transparency type " + transparency);
        }
    }

    static ColorModel getColorModel(GraphicsConfiguration self, int transparency) {
        switch (transparency) {
            case Transparency.OPAQUE: return new DirectColorModel(24, 0xFF0000, 0xFF00, 0xFF);
            case Transparency.BITMASK: return new DirectColorModel(25, 0xFF0000, 0xFF00, 0xFF, 0x1000000);
            case Transparency.TRANSLUCENT: return ColorModel.getRGBdefault();
            default: return null;
        }
    }

    static boolean isDisplayChangeSupported(GraphicsDevice self) {
        return false;
    }

    static Graphics2D createGraphics(GraphicsEnvironment self, BufferedImage image) {
        return image.createGraphics();
    }

    static Font[] getAllFonts(GraphicsEnvironment self) {
        String[] names = self.getAvailableFontFamilyNames();
        Font[] out = new Font[names.length];
        for (int i = 0; i < out.length; i++) out[i] = new Font(names[i], Font.PLAIN, 1);
        return out;
    }

    static String[] getAvailableFontFamilyNames(GraphicsEnvironment self, Locale locale) {
        return self.getAvailableFontFamilyNames();
    }

    static Point getCenterPoint(GraphicsEnvironment self) {
        Rectangle r = self.getMaximumWindowBounds();
        return new Point(r.x + r.width / 2, r.y + r.height / 2);
    }

    static Rectangle getMaximumWindowBounds(GraphicsEnvironment self) {
        return self.getDefaultScreenDevice().getDefaultConfiguration().getBounds();
    }

    static boolean isHeadless() {
        return false;
    }

    static boolean isHeadlessInstance(GraphicsEnvironment self) {
        return GraphicsEnvironment.isHeadless();
    }
}
