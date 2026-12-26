package blend;

import java.awt.AlphaComposite;
import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.awt.Graphics2D;

import org.dvb.ui.DVBAlphaComposite;
import org.dvb.ui.DVBBufferedImage;
import org.dvb.ui.DVBGraphics;
import org.dvb.ui.UnsupportedDrawingOperationException;

import testdisc.PixelText;
import testdisc.TestXlet;

/** The three composite rules every player must have, a fade, then a check of the optional rules. */
public class Blend extends TestXlet {
    private static final int[] RULES = {DVBAlphaComposite.CLEAR, DVBAlphaComposite.SRC, DVBAlphaComposite.SRC_OVER};
    private static final String[] NAMES = {"CLEAR", "SRC", "SRC OVER"};
    private static final int[] OPTIONAL = {
        DVBAlphaComposite.DST_OVER, DVBAlphaComposite.SRC_IN, DVBAlphaComposite.DST_IN,
        DVBAlphaComposite.SRC_OUT, DVBAlphaComposite.DST_OUT,
    };
    private static final String[] OPTIONAL_NAMES = {"DST OVER", "SRC IN", "DST IN", "SRC OUT", "DST OUT"};
    /** Porter-Duff results where the two squares overlap. */
    private static final int[] OPTIONAL_RESULTS = {0xdebb2f3f, 0x5a285ad2, 0x5ad22828, 0x1e285ad2, 0x66d22828};
    private final DVBBufferedImage canvas = new DVBBufferedImage(1920, 1080);

    protected Component content() {
        Component view = new Component() {
            public void paint(Graphics g) {
                synchronized (canvas) {
                    g.drawImage(canvas, 0, 0, null);
                }
            }
        };
        view.setBounds(0, 0, 1920, 1080);
        return view;
    }

    private static DVBBufferedImage tile(int rule) throws UnsupportedDrawingOperationException {
        DVBBufferedImage tile = new DVBBufferedImage(200, 200);
        DVBGraphics g = tile.createGraphics();
        g.setDVBComposite(DVBAlphaComposite.Src);
        g.setColor(new Color(210, 40, 40, 192));
        g.fillRect(0, 0, 140, 140);
        g.setDVBComposite(DVBAlphaComposite.getInstance(rule, 0.75f));
        g.setColor(new Color(40, 90, 210, 160));
        g.fillRect(60, 60, 140, 140);
        g.dispose();
        return tile;
    }

    private static boolean close(int left, int right) {
        for (int shift = 0; shift < 32; shift += 8) {
            if (Math.abs((left >> shift & 255) - (right >> shift & 255)) > 8) {
                return false;
            }
        }
        return true;
    }

    private void optional() {
        for (int i = 0; i < OPTIONAL.length; i++) {
            try {
                int found = tile(OPTIONAL[i]).getRGB(100, 100);
                board.say("rule " + OPTIONAL_NAMES[i] + (close(found, OPTIONAL_RESULTS[i]) ? " ok" : " wrong"));
                System.out.println("EVENT pixel " + Integer.toHexString(found));
            } catch (UnsupportedDrawingOperationException allowed) {
                board.say("rule " + OPTIONAL_NAMES[i] + " unsupported");
            }
        }
    }

    protected void test() throws Exception {
        DVBBufferedImage still = new DVBBufferedImage(1920, 1080);
        DVBGraphics s = still.createGraphics();
        s.setColor(new Color(16, 24, 64, 128));
        s.fillRect(100, 100, 1720, 500);
        for (int i = 0; i < RULES.length; i++) {
            int x = 260 + 560 * i;
            s.drawImage(tile(RULES[i]), x, 200, null);
            s.setColor(Color.white);
            PixelText.draw(s, NAMES[i], x, 440, 4);
        }
        s.dispose();
        for (int step = 1; step <= 10; step++) {
            synchronized (canvas) {
                Graphics2D g = (Graphics2D) canvas.getGraphics();
                g.setComposite(AlphaComposite.getInstance(AlphaComposite.SRC, step / 10f));
                g.drawImage(still, 0, 0, null);
                g.setComposite(AlphaComposite.SrcOver);
                g.setColor(new Color(250, 200, 40));
                g.fillRect(100, 850, 172 * step, 40);
                g.dispose();
            }
            scene.repaint();
            Thread.sleep(80);
        }
        board.say("faded");
        optional();
    }
}
