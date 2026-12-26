package awt;

import java.awt.*;
import java.awt.event.*;
import java.io.IOException;
import javax.media.*;
import javax.tv.xlet.*;
import org.havi.ui.*;
import org.havi.ui.event.*;

/** Scenes as windows, video components, the video device and sounds. */
public class WindowXlet implements Xlet {
    static final HSceneFactory FACTORY = HSceneFactory.getInstance();
    static HScene scene;
    static HSound sound;

    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            if (Mode.next.equals("scene")) scene();
            else if (Mode.next.equals("templates")) templates();
            else if (Mode.next.equals("video")) video();
            else if (Mode.next.equals("sound")) sound();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    static String box(Rectangle r) { return r.x + "," + r.y + " " + r.width + "x" + r.height; }

    static class Focused extends HText {
        Focused(String name) { super(name, 0, 0, 10, 10); }

        public void processHFocusEvent(HFocusEvent e) {
            super.processHFocusEvent(e);
            log((e.getID() == FocusEvent.FOCUS_GAINED ? "gained " : "lost ") + getTextContent(HState.NORMAL_STATE));
        }
    }

    static void scene() {
        scene = FACTORY.getDefaultHScene();
        log("opaque " + scene.isOpaque());
        scene.setBackgroundMode(HScene.BACKGROUND_FILL);
        log("filled " + scene.isOpaque());
        HTextButton b = new HTextButton("b");
        scene.add(b);
        log("shortcuts " + scene.addShortcut(KeyEvent.VK_UNDEFINED, b) + " " + scene.addShortcut(HRcEvent.VK_COLORED_KEY_0, b));
        Focused f = new Focused("f");
        scene.add(f);
        scene.addWindowListener(new WindowAdapter() {
            public void windowDeactivated(WindowEvent e) { log("deactivated " + (e.getSource() == scene)); }
        });
        scene.show();
        f.requestFocus();
    }

    static Component child(int i) { return scene.getComponent(i); }

    public static void refuse() {
        scene.setActive(false);
        child(1).requestFocus();
        log("owner " + scene.getFocusOwner());
    }

    public static void accept() {
        scene.setActive(true);
        child(1).requestFocus();
    }

    static HSceneTemplate wants(int what, Object value, int how) {
        HSceneTemplate t = new HSceneTemplate();
        t.setPreference(what, value, how);
        return t;
    }

    static void templates() {
        HSceneTemplate part = wants(HSceneTemplate.SCENE_SCREEN_DIMENSION, new HScreenDimension(0.5f, 0.25f),
            HSceneTemplate.REQUIRED);
        part.setPreference(HSceneTemplate.SCENE_PIXEL_LOCATION, new Point(100, 50), HSceneTemplate.PREFERRED);
        part.setPreference(HSceneTemplate.SCENE_SCREEN_LOCATION, new HScreenPoint(0.5f, 0.5f), HSceneTemplate.UNNECESSARY);
        HSceneTemplate best = FACTORY.getBestSceneTemplate(part);
        log("best " + best.getPreferenceObject(HSceneTemplate.SCENE_PIXEL_DIMENSION));
        log("screen " + ((HScreenDimension) best.getPreferenceObject(HSceneTemplate.SCENE_SCREEN_DIMENSION)).width);
        log("config " + (best.getPreferenceObject(HSceneTemplate.GRAPHICS_CONFIGURATION)
            == HScreen.getDefaultHScreen().getDefaultHGraphicsDevice().getCurrentConfiguration()));
        scene = FACTORY.getBestScene(part);
        log("scene " + box(scene.getBounds()) + " " + (FACTORY.getDefaultHScene() == scene));
        FACTORY.resizeScene(scene, wants(HSceneTemplate.SCENE_SCREEN_LOCATION, new HScreenPoint(0.75f, 0.9f),
            HSceneTemplate.REQUIRED));
        log("moved " + box(scene.getBounds()));
        FACTORY.resizeScene(scene, wants(HSceneTemplate.SCENE_PIXEL_DIMENSION, HSceneTemplate.LARGEST_PIXEL_DIMENSION,
            HSceneTemplate.REQUIRED));
        log("largest " + box(scene.getBounds()));
        scene.dispose();
        scene.dispose();
        try {
            FACTORY.resizeScene(scene, part);
        } catch (IllegalStateException e) {
            log("disposed");
        }
        log("another " + (FACTORY.getDefaultHScene() != scene));
    }

    static class Film extends HVideoComponent {
        Film() { setBounds(5, 5, 10, 10); }
    }

    static void video() throws Exception {
        scene = FACTORY.getDefaultHScene();
        Container inner = new HContainer(10, 10, 50, 50);
        final Film film = new Film();
        inner.add(film);
        scene.add(inner);
        scene.setVisible(true);
        HScreenLocationModifiedListener ear = new HScreenLocationModifiedListener() {
            public void report(HScreenLocationModifiedEvent e) {
                log("film at " + film.getLocationOnScreen().x + " " + (e.getSource() == film));
            }
        };
        film.addOnScreenLocationModifiedListener(ear);
        film.setLocation(7, 5);
        inner.setLocation(20, 10);
        inner.setSize(60, 60);
        scene.setBounds(100, 0, 200, 200);
        film.removeOnScreenLocationModifiedListener(ear);
        film.setLocation(9, 5);
        HVideoDevice device = film.getVideoDevice();
        log("idle " + device.getVideoSource() + " " + device.getVideoController());
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:00001"));
        p.start();
        log("busy " + device.getVideoSource() + " " + (device.getVideoController() == p));
        p.close();
        log("closed " + device.getVideoController());
    }

    static void sound() throws Exception {
        sound = new HSound();
        sound.play();
        sound.stop();
        try {
            sound.load("/bd/none.wav");
        } catch (IOException e) {
            log("missing");
        }
        try {
            sound.set(new byte[] {1, 2, 3, 4});
        } catch (IllegalArgumentException e) {
            log("not a sound");
        }
        sound.set("RIFF....WAVE".getBytes());
        sound.play();
        sound.load("bd://SOUND:01");
        sound.play();
        sound.play();
        sound.stop();
        sound.play();
    }

    public static void loop() { sound.loop(); }

    public static void silence() { sound.dispose(); }
}
