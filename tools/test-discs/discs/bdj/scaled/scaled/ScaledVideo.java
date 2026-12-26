package scaled;

import java.awt.AlphaComposite;
import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.Rectangle;

import javax.media.Player;
import javax.tv.media.AWTVideoSize;
import javax.tv.media.AWTVideoSizeControl;

import testdisc.Film;
import testdisc.PixelText;
import testdisc.TestXlet;

/** Video scaled into a quarter of the screen behind a hole in the graphics. */
public class ScaledVideo extends TestXlet {
    private static final Rectangle WINDOW = new Rectangle(1200, 120, 640, 360);

    protected Component content() {
        Component view = new Component() {
            public void paint(Graphics g) {
                Graphics2D g2 = (Graphics2D) g;
                g2.setColor(new Color(16, 24, 64));
                g2.fillRect(0, 0, 1920, 1080);
                g2.setComposite(AlphaComposite.Clear);
                g2.fillRect(WINDOW.x, WINDOW.y, WINDOW.width, WINDOW.height);
                g2.setComposite(AlphaComposite.SrcOver);
                g2.setColor(Color.white);
                g2.drawRect(WINDOW.x - 2, WINDOW.y - 2, WINDOW.width + 3, WINDOW.height + 3);
                PixelText.draw(g2, "SCALED VIDEO", 160, 160, 8);
            }
        };
        view.setBounds(0, 0, 1920, 1080);
        return view;
    }

    private static String text(Rectangle r) {
        return r.x + "," + r.y + " " + r.width + "X" + r.height;
    }

    protected void test() throws Exception {
        Player player = Film.open(0);
        player.start();
        Thread.sleep(800);
        AWTVideoSizeControl control =
                (AWTVideoSizeControl) player.getControl("javax.tv.media.AWTVideoSizeControl");
        board.say("control " + (control != null));
        board.say("source " + control.getSourceVideoSize().width + "X" + control.getSourceVideoSize().height);
        AWTVideoSize wanted = new AWTVideoSize(new Rectangle(0, 0, 1920, 1080), WINDOW);
        board.say("allowed " + text(control.checkSize(wanted).getDestination()));
        board.say("set " + control.setSize(wanted));
        board.say("size " + text(control.getSize().getDestination()));
    }
}
