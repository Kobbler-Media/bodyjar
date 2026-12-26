package drawing;

import java.awt.*;
import javax.tv.xlet.*;
import org.havi.ui.*;

/** A PNG icon and a JPEG button, both loaded by path relative to the xlet's home. */
public class ImageMenuXlet implements Xlet {
    static HStaticIcon picture;

    public static void print(String s) { System.out.println(s); }

    public static void repaintFrame() {
        Graphics g = picture.getGraphics();
        picture.paint(g);
        g.dispose();
        Toolkit.getDefaultToolkit().sync();
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        Toolkit tk = Toolkit.getDefaultToolkit();
        Image png = tk.getImage("menu.png");
        Image jpg = tk.getImage("menu.jpg");
        print("cache-hit:" + (png == tk.getImage("menu.png")));
        print("jpg-distinct:" + (jpg != png));

        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        picture = new HStaticIcon(png, 600, 300, 16, 16);
        picture.setBordersEnabled(false);
        HGraphicButton banner = new HGraphicButton(jpg, 900, 300, 16, 16);
        banner.setBordersEnabled(false);
        scene.add(picture);
        scene.add(banner);
        scene.setVisible(true);
    }

    public void startXlet() throws XletStateChangeException { print("ready"); }
    public void pauseXlet() {}
    public void destroyXlet(boolean unconditional) throws XletStateChangeException { print("destroy"); }
}
