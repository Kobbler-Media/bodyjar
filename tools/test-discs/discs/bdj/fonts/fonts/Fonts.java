package fonts;

import java.awt.Color;
import java.awt.Component;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics;

import org.dvb.ui.FontFactory;

import testdisc.TestXlet;

/** Fonts from the disc's AUXDATA index and from the xlet's own JAR. */
public class Fonts extends TestXlet {
    private Font[] fonts = new Font[0];

    protected Component content() {
        Component view = new Component() {
            public void paint(Graphics g) {
                g.setColor(new Color(16, 24, 64));
                g.fillRect(100, 100, 1720, 880);
                Font[] all = fonts;
                for (int i = 0; i < all.length; i++) {
                    g.setFont(all[i]);
                    g.setColor(Color.white);
                    g.drawString("Hamburgefonstiv 0123", 160, 220 + 180 * i);
                    g.setColor(new Color(250, 200, 40));
                    g.drawLine(160, 220 + 180 * i, 160 + g.getFontMetrics().stringWidth("Hamburgefonstiv 0123"), 220 + 180 * i);
                }
            }
        };
        view.setBounds(0, 0, 1920, 1080);
        return view;
    }

    private void measure(String name, Font font) {
        FontMetrics metrics = scene.getFontMetrics(font);
        board.say(name + " " + font.getSize() + " width " + metrics.stringWidth("Hamburgefonstiv") + " ascent " + metrics.getAscent());
    }

    protected void test() throws Exception {
        FontFactory disc = new FontFactory();
        Font sans = disc.createFont("Test Sans", Font.PLAIN, 72);
        Font bold = disc.createFont("Test Sans", Font.BOLD, 72);
        Font serif = new FontFactory(getClass().getResource("/serif.ttf")).createFont("Liberation Serif", Font.PLAIN, 96);
        measure("sans", sans);
        measure("bold", bold);
        measure("serif", serif);
        try {
            disc.createFont("No Such Font", Font.PLAIN, 20);
            board.say("missing font found");
        } catch (Exception expected) {
            board.say("missing font " + expected.getClass().getName());
        }
        fonts = new Font[] {sans, bold, serif, disc.createFont("Test Sans", Font.PLAIN, 36)};
        scene.repaint();
    }
}
