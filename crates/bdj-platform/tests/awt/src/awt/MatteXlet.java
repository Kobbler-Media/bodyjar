package awt;

import java.awt.*;
import javax.tv.xlet.*;
import org.dvb.ui.DVBBufferedImage;
import org.havi.ui.*;

/** Components and containers under mattes. */
public class MatteXlet implements Xlet {
    static HScene scene;
    static HFlatMatte flat;
    static HAnimateEffect effect;
    static Box worn;

    static class Box extends HComponent {
        private final Color color;

        Box(Color color, int x, int y, HMatte matte) throws HMatteException {
            super(x, y, 20, 20);
            this.color = color;
            setMatte(matte);
        }

        public void paint(Graphics g) {
            g.setColor(color);
            g.fillRect(0, 0, 20, 20);
        }
    }

    /** Paints its left half, its children, then a stripe across everything. */
    static class Group extends HContainer {
        Group(int x, HMatte matte) throws HMatteException {
            super(x, 50, 20, 20);
            setMatte(matte);
            add(new Box(Color.blue, 5, 5, null));
        }

        public void paint(Graphics g) {
            g.setColor(Color.red);
            g.fillRect(0, 0, 10, 20);
            super.paint(g);
            g.setColor(Color.green);
            g.fillRect(0, 10, 20, 2);
        }
    }

    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        scene = HSceneFactory.getInstance().getDefaultHScene();
        try {
            if (Mode.next.equals("still")) still();
            else if (Mode.next.equals("flat")) animate(new HFlatEffectMatte(new float[] {1f, 0.5f, 0f}));
            else animate(new HImageEffectMatte(new Image[] {hole(20, 0xFF), null, hole(20, 0)}));
        } catch (Throwable t) {
            log("failed " + t);
        }
        scene.setVisible(true);
        log("ready");
    }

    private static Image hole(int size, int alpha) {
        DVBBufferedImage i = new DVBBufferedImage(size, size);
        for (int y = 0; y < size; y++) for (int x = 0; x < size; x++) i.setRGB(x, y, alpha << 24);
        return i;
    }

    private static void still() throws Exception {
        flat = new HFlatMatte(0.5f);
        scene.add(new Box(Color.red, 0, 0, flat));
        HImageMatte image = new HImageMatte(hole(5, 0));
        image.setOffset(new Point(10, 10));
        scene.add(new Box(Color.red, 30, 0, image));
        scene.add(new Box(Color.red, 60, 0, new HImageMatte()));
        scene.add(new Group(0, new HFlatMatte(0f)));
        Group grouped = new Group(30, new HFlatMatte(0f));
        grouped.group();
        scene.add(grouped);
        scene.add(new Group(60, null));
        try {
            new Box(Color.red, 0, 0, new HMatte() {});
        } catch (HMatteException e) {
            log("unknown matte refused");
        }
    }

    public static void brighten() { flat.setMatteData(1f); }

    private static void animate(HMatte matte) throws Exception {
        effect = (HAnimateEffect) matte;
        log("defaults " + effect.isAnimated() + " " + effect.getDelay() + " " + effect.getPlayMode() + " "
            + effect.getRepeatCount());
        effect.setRepeatCount(1);
        worn = new Box(Color.red, 0, 0, matte);
        scene.add(worn);
    }

    public static void play() throws Exception {
        effect.start();
        try {
            worn.setMatte(null);
        } catch (Exception e) {
            log("running " + effect.isAnimated() + " " + (e instanceof HMatteException));
        }
    }

    public static void report() throws Exception {
        log("animated " + effect.isAnimated() + " " + effect.getPosition());
    }

    public static void back() throws Exception { effect.setPosition(-3); }

    public static void take() throws Exception {
        effect.setPosition(99);
        worn.setMatte(null);
    }
}
