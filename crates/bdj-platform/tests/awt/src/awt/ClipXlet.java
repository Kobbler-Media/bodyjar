package awt;

import java.awt.*;
import org.dvb.ui.DVBBufferedImage;

/** Drawing through a triangular clip; clip.rs holds the expected pixels. */
public class ClipXlet {
    private static final int W = 12, H = 8;
    private static final int[] XS = {0, 9, 0}, YS = {0, 0, 9};
    private static DVBBufferedImage image;

    private static Graphics fresh() {
        image = new DVBBufferedImage(W, H);
        Graphics g = image.createGraphics();
        g.setColor(Color.red);
        return g;
    }

    private static Polygon triangle() { return new Polygon(XS, YS, 3); }

    private static void show(String name) {
        int[] px = image.getRGB(0, 0, W, H, null, 0, W);
        StringBuffer out = new StringBuffer("== " + name + "\n");
        for (int y = 0; y < H; y++) {
            for (int x = 0; x < W; x++) {
                int p = px[y * W + x];
                out.append(p == 0 ? '.' : p == 0xFFFF0000 ? 'R' : p == 0xFF0000FF ? 'B' : p == 0xFF00FF00 ? 'G' : '?');
            }
            out.append('\n');
        }
        System.out.print(out.toString());
    }

    private static String show(Rectangle r) { return r.x + "," + r.y + "," + r.width + "," + r.height; }

    public static void run() {
        Graphics g = fresh();
        g.setClip(triangle());
        g.fillRect(0, 0, W, H);
        show("rect");
        System.out.println("bounds " + show(g.getClipBounds()) + " hit " + g.hitClip(0, 0, 1, 1)
            + " " + g.hitClip(6, 6, 2, 2) + " points " + ((Polygon) g.getClip()).npoints);

        g = fresh();
        g.translate(2, 0);
        g.setClip(triangle());
        g.clipRect(1, 1, 4, 4);
        Shape cut = g.getClip();
        g.fillOval(-20, -20, 60, 60);
        show("cut");
        g.setClip(0, 0, W, H);
        g.setClip(cut);
        g.setColor(Color.blue);
        g.fillRect(-9, -9, 99, 99);
        g.setClip(null);
        g.setColor(Color.green);
        g.fillRect(9, 7, 1, 1);
        show("again");
        System.out.println("cut " + show(cut.getBounds()));

        DVBBufferedImage blue = new DVBBufferedImage(3, 2);
        Graphics b = blue.getGraphics();
        b.setColor(Color.blue);
        b.fillRect(0, 0, 3, 2);
        g = fresh();
        g.setClip(triangle());
        g.drawImage(blue, 0, 0, W, H, null);
        g.drawLine(0, 1, 11, 1);
        g.fillPolygon(new int[] {0, 12, 12, 0}, new int[] {6, 6, 8, 8}, 4);
        Graphics child = g.create(0, 3, 12, 1);
        child.setColor(Color.green);
        child.fillRect(0, 0, 99, 99);
        show("mixed");

        g = fresh();
        g.setClip(triangle());
        g.setFont(new Font("SansSerif", Font.PLAIN, 60));
        g.drawString("MMM", -10, 30);
        show("text");

        g = fresh();
        g.setClip(triangle());
        Container box = new Container();
        box.setBounds(0, 0, W, H);
        Component child2 = new Component() {
            public void paint(Graphics g) {
                g.setClip(0, 0, 99, 99);
                g.fillRect(0, 0, 99, 99);
            }
        };
        child2.setForeground(Color.green);
        child2.setBounds(1, 2, 9, 9);
        box.add(child2);
        box.paint(g);
        show("component");

        g = fresh();
        g.setClip(new Polygon());
        g.fillRect(0, 0, W, H);
        show("empty");    }
}
