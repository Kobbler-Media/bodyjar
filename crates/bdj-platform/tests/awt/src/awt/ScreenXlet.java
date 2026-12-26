package awt;

import java.awt.*;
import java.io.*;
import javax.tv.xlet.*;
import org.davic.resources.*;
import org.havi.ui.*;
import org.havi.ui.event.*;

/** Screen devices: backgrounds, resolutions and who may change them. */
public class ScreenXlet implements Xlet, ResourceClient, HBackgroundImageListener, Runnable {
    static final HScreen SCREEN = HScreen.getDefaultHScreen();
    static final HBackgroundDevice BACK = SCREEN.getDefaultHBackgroundDevice();
    static final HGraphicsDevice GRAPHICS = SCREEN.getDefaultHGraphicsDevice();
    static HScene scene;
    static String job;

    static synchronized void log(String s) { System.out.println(s); }

    public boolean requestRelease(ResourceProxy p, Object o) { return false; }
    public void release(ResourceProxy p) {}
    public void notifyRelease(ResourceProxy p) {}

    public void imageLoaded(HBackgroundImageEvent e) {
        HBackgroundImage i = (HBackgroundImage) e.getSource();
        log("loaded " + e.getID() + " " + i.getWidth() + "x" + i.getHeight());
    }

    public void imageLoadFailed(HBackgroundImageEvent e) { log("load failure " + e.getID()); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) { ask("quit"); }

    public void startXlet() {
        try {
            if (Mode.next.equals("background")) background();
            else if (Mode.next.equals("templates")) templates();
            else graphics();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    static HStillImageBackgroundConfiguration still() {
        return (HStillImageBackgroundConfiguration) BACK.getCurrentConfiguration();
    }

    static void color(Color c) {
        try {
            still().setColor(c);
            log("color " + (still().getColor() == c));
        } catch (Exception e) {
            log("color " + e.getClass().getName());
        }
    }

    static void display(String what, HStillImageBackgroundConfiguration on, HBackgroundImage i, HScreenRectangle r) {
        try {
            if (r == null) on.displayImage(i);
            else on.displayImage(i, r);
            log(what + " shown");
        } catch (Throwable e) {
            log(what + " " + e.getClass().getName());
        }
    }

    static byte[] read(String name) throws IOException {
        DataInputStream in = new DataInputStream(new FileInputStream(name));
        byte[] b = new byte[(int) new File(name).length()];
        in.readFully(b);
        in.close();
        return b;
    }

    void background() throws Exception {
        HBackgroundImage pic = new HBackgroundImage("/bd/pic.png");
        color(Color.red);
        display("unreserved", still(), pic, null);
        BACK.reserveDevice(this);
        color(Color.green);
        pic.load(this);
        new HBackgroundImage(read("/bd/pic.png")).load(this);
        new HBackgroundImage(new java.net.URL("file:/bd/pic.png")).load(this);
        new HBackgroundImage("/bd/none.png").load(this);
        new HBackgroundImage("/bd/bad.png").load(this);
        display("null", still(), null, null);
        display("missing", still(), new HBackgroundImage("/bd/none.png"), null);
        display("broken", still(), new HBackgroundImage("/bd/bad.png"), null);
        display("idle", (HStillImageBackgroundConfiguration) BACK.getConfigurations()[1], pic, null);
        new Thread(this).start();
    }

    static synchronized void ask(String job) {
        ScreenXlet.job = job;
        ScreenXlet.class.notifyAll();
    }

    static synchronized String next() throws InterruptedException {
        while (job == null) ScreenXlet.class.wait();
        String next = job;
        job = null;
        return next;
    }

    /** Works for the tests as the application, whose reservations these are. */
    public void run() {
        try {
            for (String s = next(); !s.equals("quit"); s = next()) {
                if (s.equals("part")) quarter();
                else if (s.equals("whole")) display("whole", still(), new HBackgroundImage("/bd/pic.png"), null);
                else color(Color.blue);
            }
        } catch (InterruptedException e) {
            log("failed " + e);
        }
    }

    static void quarter() {
        display("part", still(), new HBackgroundImage("/bd/pic.png"), new HScreenRectangle(0.5f, 0.5f, 0.25f, 0.25f));
    }

    public static void part() { ask("part"); }
    public static void whole() { ask("whole"); }
    public static void blue() { ask("blue"); }

    static String mode(HScreenConfiguration c) {
        if (c == null) return "none";
        Dimension d = c.getPixelResolution();
        return d.width + "x" + d.height;
    }

    static HGraphicsConfigTemplate want(int what, Object value, int how) {
        HGraphicsConfigTemplate t = new HGraphicsConfigTemplate();
        t.setPreference(what, value, how);
        return t;
    }

    void templates() throws Exception {
        final int size = HScreenConfigTemplate.PIXEL_RESOLUTION, shape = HScreenConfigTemplate.PIXEL_ASPECT_RATIO;
        final int must = HScreenConfigTemplate.REQUIRED;
        HGraphicsConfigTemplate sd = want(size, new Dimension(720, 480), must);
        HGraphicsConfigTemplate odd = want(size, new Dimension(640, 480), must);
        log("null " + mode(GRAPHICS.getBestConfiguration((HGraphicsConfigTemplate) null)));
        log("sd " + mode(GRAPHICS.getBestConfiguration(sd)));
        log("odd " + mode(GRAPHICS.getBestConfiguration(odd)));
        log("order " + mode(GRAPHICS.getBestConfiguration(new HGraphicsConfigTemplate[] {
            odd, sd, want(size, new Dimension(1920, 1080), must)})));
        log("wide " + mode(GRAPHICS.getBestConfiguration(want(shape, new Dimension(16, 9), must))));
        log("narrow " + mode(GRAPHICS.getBestConfiguration(want(shape, new Dimension(4, 3), must))));
        HGraphicsConfiguration[] all = GRAPHICS.getConfigurations();
        String own = "";
        for (int i = 0; i < all.length; i++) {
            own += mode(GRAPHICS.getBestConfiguration(all[i].getConfigTemplate())) + " ";
        }
        log("own " + own);
        HBackgroundConfigTemplate image = new HBackgroundConfigTemplate();
        image.setPreference(HBackgroundConfigTemplate.STILL_IMAGE, must);
        log("still " + (BACK.getBestConfiguration(image) instanceof HStillImageBackgroundConfiguration));
        log("offset " + all[0].getOffset(all[1]));
        log("convert " + all[0].convertTo(all[1], new Point(960, 540)));
        log("punch " + all[0].getPunchThroughToBackgroundColor(new Color(1, 2, 3), 100)
            + all[0].getPunchThroughToBackgroundColor(0).getAlpha());
    }

    void graphics() throws Exception {
        scene = HSceneFactory.getInstance().getDefaultHScene();
        scene.setBackgroundMode(HScene.BACKGROUND_FILL);
        scene.setBackground(Color.red);
        scene.setVisible(true);
        GRAPHICS.addScreenConfigurationListener(new Said("any"));
        GRAPHICS.addScreenConfigurationListener(new Said("hd"), want(
            HScreenConfigTemplate.PIXEL_RESOLUTION, new Dimension(1280, 720), HScreenConfigTemplate.REQUIRED));
    }

    static class Said implements HScreenConfigurationListener {
        private final String name;
        Said(String name) { this.name = name; }
        public void report(HScreenConfigurationEvent e) { log(name + " " + (e.getSource() == GRAPHICS)); }
    }

    static void use(int mode) {
        try {
            HGraphicsConfiguration c = GRAPHICS.getConfigurations()[mode];
            log("set " + GRAPHICS.setGraphicsConfiguration(c) + " " + mode(GRAPHICS.getCurrentConfiguration()));
        } catch (Exception e) {
            log("failed " + e);
        }
        Rectangle b = scene.getBounds();
        log("scene " + b.width + "x" + b.height);
        Dimension d = Toolkit.getDefaultToolkit().getScreenSize();
        log("toolkit " + d.width + "x" + d.height);
        HScreenRectangle all = scene.getPixelCoordinatesHScreenRectangle(b);
        log("share " + all.width + " " + all.height);
        Container c = new Container();
        c.setBounds(10, 20, 30, 40);
        scene.add(c);
        Rectangle r = GRAPHICS.getCurrentConfiguration().getPixelCoordinatesHScreenRectangle(
            new HScreenRectangle(0.5f, 0.5f, 0.1f, 0.1f), c);
        log("inside " + r.x + "," + r.y + " " + r.width + "x" + r.height);
        scene.remove(c);
    }

    public static void hd() { use(1); }
    public static void sd() { use(4); }
}
