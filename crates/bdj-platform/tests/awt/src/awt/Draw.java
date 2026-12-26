package awt;

import java.awt.*;
import java.awt.image.BufferedImage;
import org.dvb.ui.DVBAlphaComposite;
import org.dvb.ui.DVBBufferedImage;
import org.dvb.ui.DVBColor;
import org.dvb.ui.DVBGraphics;

/** One small picture per drawing family; draw.rs holds the expected pixels. */
public class Draw {
    private static final int W = 12, H = 8;

    private static DVBBufferedImage image = new DVBBufferedImage(W, H);

    private static DVBGraphics fresh(Color c) {
        image = new DVBBufferedImage(W, H);
        DVBGraphics g = image.createGraphics();
        g.setColor(c);
        return g;
    }

    private static char glyph(int argb) {
        switch (argb) {
            case 0: return '.';
            case 0xFFFF0000: return 'R';
            case 0xFF00FF00: return 'G';
            case 0xFF0000FF: return 'B';
            case 0xFFFFFFFF: return 'W';
            case 0xFF000000: return 'K';
            case 0x7FFF0000: return 'h';
            case 0x800000FF: return 'b';
            default: return '?';
        }
    }

    private static void show(String name) {
        int[] px = image.getRGB(0, 0, W, H, null, 0, W);
        StringBuffer out = new StringBuffer("== " + name + "\n");
        for (int y = 0; y < H; y++) {
            for (int x = 0; x < W; x++) out.append(glyph(px[y * W + x]));
            out.append('\n');
        }
        System.out.print(out.toString());
    }

    /** 3x2 image: red, green, blue / white, black, transparent. */
    private static DVBBufferedImage tile() {
        DVBBufferedImage t = new DVBBufferedImage(3, 2);
        t.setRGB(0, 0, 3, 2, new int[] {
            0xFFFF0000, 0xFF00FF00, 0xFF0000FF, 0xFFFFFFFF, 0xFF000000, 0
        }, 0, 3);
        return t;
    }

    public static void run() throws Exception {
        DVBGraphics g = fresh(Color.red);
        g.fillRect(1, 1, 3, 2);
        g.drawRect(6, 1, 4, 3);
        g.setColor(Color.blue);
        g.drawLine(0, 7, 5, 7);
        g.drawLine(0, 5, 2, 7);
        show("rects");

        g = fresh(Color.red);
        g.translate(2, 1);
        g.clipRect(0, 0, 4, 3);
        g.fillRect(-9, -9, 99, 99);
        Rectangle clip = g.getClipBounds();
        Graphics child = g.create(1, 1, 2, 9);
        child.setColor(Color.green);
        child.fillRect(0, 0, 9, 9);
        child.dispose();
        child.fillRect(0, 0, 99, 99);
        g.setClip(null);
        g.setColor(Color.blue);
        g.fillRect(8, 5, 9, 9);
        show("clip");
        System.out.println(clip.x + "," + clip.y + "," + clip.width + "," + clip.height);

        g = fresh(Color.red);
        g.drawImage(tile(), 0, 0, null);
        g.drawImage(tile(), 4, 0, Color.green, null);
        g.drawImage(tile(), 0, 3, 3, 5, 3, 0, 0, 2, null);
        g.drawImage(tile(), 4, 3, 7, 5, 0, 2, 3, 0, null);
        g.drawImage(tile(), 8, 3, 9, 5, 1, 0, 2, 2, null);
        g.copyArea(0, 0, 3, 2, 8, 0);
        show("images");

        g = fresh(Color.red);
        g.fillRect(0, 0, 12, 4);
        g.setComposite(AlphaComposite.Clear);
        g.fillRect(1, 1, 2, 2);
        g.setComposite(AlphaComposite.Src);
        g.setColor(new DVBColor(0, 0, 255, 128));
        g.fillRect(4, 1, 2, 2);
        g.setDVBComposite(DVBAlphaComposite.DstOver);
        g.fillRect(7, 2, 2, 4);
        g.setDVBComposite(DVBAlphaComposite.getInstance(DVBAlphaComposite.SRC_OVER, 0.5f));
        g.setColor(Color.red);
        g.fillRect(0, 6, 3, 1);
        show("composites");
        System.out.println(g.getDVBComposite().getAlpha() + " "
            + (AlphaComposite.getInstance(AlphaComposite.SRC) == AlphaComposite.Src));

        g = fresh(Color.red);
        g.fillPolygon(new int[] {0, 6, 0}, new int[] {0, 0, 6}, 3);
        g.setColor(Color.blue);
        g.drawPolygon(new int[] {7, 11, 11}, new int[] {0, 0, 4}, 3);
        g.setColor(Color.green);
        g.drawPolyline(new int[] {7, 11, 11}, new int[] {6, 6, 7}, 3);
        show("polygons");

        g = fresh(Color.red);
        g.setBackground(Color.white);
        g.clearRect(0, 0, 3, 3);
        g.setXORMode(Color.white);
        g.setColor(Color.black);
        g.fillRect(1, 1, 1, 1);
        g.setPaintMode();
        g.fillRect(5, 1, 1, 1);
        show("clear");

        DVBBufferedImage big = new DVBBufferedImage(2, 1);
        big.setRGB(0, 0, 0xFFFF0000);
        big.setRGB(1, 0, 0xFF0000FF);
        Image fast = big.getScaledInstance(8, 2, Image.SCALE_REPLICATE);
        g = fresh(Color.red);
        g.drawImage(fast, 0, 0, null);
        show("scaled");

        FontMetrics fm = g.getFontMetrics(new Font("SansSerif", Font.PLAIN, 24));
        System.out.println("metrics " + fm.charWidth('M') + " " + fm.stringWidth("ML") + " "
            + (fm.getHeight() == fm.getAscent() + fm.getDescent()) + " " + (fm.getAscent() > 15));

        BufferedImage rgb = new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB);
        System.out.println("rgb " + Integer.toHexString(rgb.getRGB(0, 0)));
        try {
            image.getRGB(W, 0);
            System.out.println("no fault");
        } catch (ArrayIndexOutOfBoundsException e) {
            System.out.println("fault");
        }
    }
}
