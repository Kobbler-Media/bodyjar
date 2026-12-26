package awt;

import java.awt.*;
import java.awt.image.*;
import javax.tv.xlet.*;
import org.havi.ui.*;

/** Images made by producers, drawn by a component that observes them. */
public class PictureXlet implements Xlet {
    static final int[] PIXELS = new int[400];
    static MemoryImageSource source;

    static void fill(int argb) {
        for (int i = 0; i < PIXELS.length; i++) PIXELS[i] = argb;
    }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() throws XletStateChangeException {
        fill(0xFFFF0000);
        source = new MemoryImageSource(20, 20, PIXELS, 0, 20);
        source.setAnimated(true);
        final Image moving = Toolkit.getDefaultToolkit().createImage(source);
        ImageFilter toBlue = new RGBImageFilter() {
            public int filterRGB(int x, int y, int rgb) { return x < 10 ? 0xFF0000FF : 0; }
        };
        final Image filtered = Toolkit.getDefaultToolkit().createImage(new FilteredImageSource(moving.getSource(), toBlue));
        final Image large = moving.getScaledInstance(40, 40, Image.SCALE_SMOOTH);
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        Component c = new Component() {
            public void paint(Graphics g) {
                g.drawImage(moving, 0, 0, this);
                g.drawImage(filtered, 20, 0, this);
                g.drawImage(large, 40, 0, this);
            }
        };
        c.setBounds(0, 0, 100, 50);
        scene.add(c);
        scene.setVisible(true);
        System.out.println("ready");
    }

    public static void change() {
        fill(0xFF00FF00);
        source.newPixels(0, 0, 20, 10);
    }
}
