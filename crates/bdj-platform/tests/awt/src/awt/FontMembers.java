package awt;

import java.awt.*;
import java.awt.image.BufferedImage;
import java.io.*;
import java.util.Locale;

/** Derives fonts and reads them from streams and files. */
public class FontMembers {
    private static void log(String s) {
        System.out.println(s);
    }

    private static int width(Font f) {
        return Toolkit.getDefaultToolkit().getFontMetrics(f).stringWidth("Width");
    }

    private static String show(Font f) {
        return f.getName() + "/" + f.getFontName() + "/" + f.getPSName() + " " + f.getStyle() + " " + f.getSize() + " "
            + f.getSize2D() + " " + width(f);
    }

    public static void run() throws Exception {
        Font plain = new Font("Dialog", Font.PLAIN, 20);
        log("plain " + show(plain));
        log("bold " + show(plain.deriveFont(Font.BOLD)));
        log("size " + show(plain.deriveFont(29.6f)));
        log("both " + show(plain.deriveFont(Font.BOLD, 40)));
        log("named " + show(new Font("Liberation Mono", Font.PLAIN, 10)));
        log("equal " + plain.equals(plain.deriveFont(20f)) + plain.equals(plain.deriveFont(20.1f))
            + (plain.hashCode() == plain.deriveFont(20f).hashCode()) + plain);

        InputStream in = new FileInputStream("/bd/fonts.ttc");
        Font read = Font.createFont(Font.TRUETYPE_FONT, in);
        in.close();
        log("read " + show(read));
        log("read bold " + show(read.deriveFont(Font.BOLD, 40)));
        log("read italic " + show(read.deriveFont(Font.ITALIC, 40)));
        log("file " + show(Font.createFont(Font.TRUETYPE_FONT, new File("/bd/mono.ttf")).deriveFont(10f)));
        try {
            Font.createFont(Font.TRUETYPE_FONT, new ByteArrayInputStream(new byte[100]));
        } catch (FontFormatException e) {
            log("broken");
        }
        try {
            Font.createFont(7, new ByteArrayInputStream(new byte[100]));
        } catch (IllegalArgumentException e) {
            log("format " + e.getMessage());
        }

        log("glyphs " + plain.canDisplay('A') + plain.canDisplay('\u4e00') + plain.canDisplayUpTo("AB\u4e00")
            + plain.canDisplayUpTo("AB") + plain.canDisplayUpTo(new char[] {'\u4e00', 'a', '\u4e00'}, 1, 3)
            + (plain.getNumGlyphs() > 1000) + plain.getMissingGlyphCode() + plain.getFamily(Locale.ENGLISH));

        GraphicsEnvironment env = GraphicsEnvironment.getLocalGraphicsEnvironment();
        log("fonts " + env.getAllFonts().length + env.getAllFonts()[0].getSize() + env.getCenterPoint()
            + GraphicsEnvironment.isHeadless());
        GraphicsConfiguration gc = env.getDefaultScreenDevice().getDefaultConfiguration();
        log("images " + gc.createCompatibleImage(2, 2, Transparency.OPAQUE).getType()
            + gc.createCompatibleImage(2, 2, Transparency.TRANSLUCENT).getType());

        BufferedImage a = picture(read.deriveFont(Font.BOLD, 30), false);
        BufferedImage b = picture(new Font("SansSerif", Font.BOLD, 30), true);
        int ink = 0, different = 0;
        for (int y = 0; y < 40; y++) {
            for (int x = 0; x < 60; x++) {
                if (a.getRGB(x, y) != 0) ink++;
                if (a.getRGB(x, y) != b.getRGB(x, y)) different++;
            }
        }
        log("ink " + (ink > 100) + " different " + different);
    }

    private static BufferedImage picture(Font f, boolean moved) {
        BufferedImage image = new BufferedImage(60, 40, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setFont(f);
        g.setColor(Color.white);
        if (moved) g.translate(5.0, 0.0);
        g.drawString("Wi", moved ? 0.2f : 5f, 29.8f);
        return image;
    }
}
