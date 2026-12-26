package awt;

import java.awt.*;
import java.awt.image.BufferedImage;
import javax.media.Time;
import javax.tv.graphics.TVContainer;
import javax.tv.xlet.*;
import org.bluray.ui.*;
import org.havi.ui.*;

/** Frame-accurate animations; animation.rs holds the expected pixels. */
public class AnimationXlet implements Xlet {
    static HScene scene;
    static FrameAccurateAnimation animation;

    static synchronized void log(String s) { System.out.println(s); }

    static Image tile(Color c) {
        BufferedImage i = new BufferedImage(4, 4, BufferedImage.TYPE_INT_ARGB);
        Graphics g = i.getGraphics();
        g.setColor(c);
        g.fillRect(0, 0, 4, 4);
        return i;
    }

    static final Image[] TILES = { tile(Color.red), tile(Color.green), tile(Color.blue) };

    public void initXlet(XletContext c) {
        scene = (HScene) TVContainer.getRootContainer(c);
        log("root " + (scene == HSceneFactory.getInstance().getDefaultHScene()));
    }

    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            String mode = Mode.next;
            if (mode.equals("once")) once();
            else if (mode.equals("arguments")) arguments();
            else if (mode.equals("loop")) loop();
            else if (mode.equals("sync")) sync();
            else if (mode.equals("custom")) custom();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private static ImageFrameAccurateAnimation images(AnimationParameters p, int mode) {
        return ImageFrameAccurateAnimation.getInstance(TILES, new Dimension(4, 4), p, mode);
    }

    private static void show(FrameAccurateAnimation a, int x, int y) {
        animation = a;
        a.setLocation(x, y);
        scene.add(a);
        scene.setVisible(true);
    }

    private void once() throws Exception {
        FrameAccurateAnimation.setDefaultFrameRate(FrameAccurateAnimation.FRAME_RATE_50);
        AnimationParameters p = new AnimationParameters();
        p.scaleFactor = 2;
        p.repeatCount = new int[] {0, 1, 0};
        ImageFrameAccurateAnimation a = images(p, ImageFrameAccurateAnimation.PLAY_ONCE);
        show(a, 10, 20);
        log("size " + a.getWidth() + "x" + a.getHeight() + " " + a.getFrameRate());
        a.start();
        log("animated " + a.isAnimated());
        while (a.isAnimated()) Thread.sleep(5);
        log("done " + a.getPosition() + " " + a.getCompletedFrameCount());
    }

    private void loop() {
        ImageFrameAccurateAnimation a = images(new AnimationParameters(), ImageFrameAccurateAnimation.PLAY_REPEATING);
        show(a, 0, 0);
        a.start();
        a.start();
    }

    public static void halt() {
        animation.stop();
        log("stopped " + animation.isAnimated());
    }

    public static void destroy() {
        animation.destroy();
        try {
            animation.start();
        } catch (IllegalStateException e) {
            log("destroyed");
        }
    }

    private void sync() throws Exception {
        FrameAccurateAnimation.setDefaultFrameRate(FrameAccurateAnimation.FRAME_RATE_25);
        SyncFrameAccurateAnimation a =
            SyncFrameAccurateAnimation.getInstance(new Dimension(8, 8), 2, new AnimationParameters());
        show(a, 30, 0);
        try {
            a.getAnimationFrameTime(0);
        } catch (IllegalStateException e) {
            log("no time yet");
        }
        Graphics2D g = a.startDrawing(0);
        g.setColor(Color.red);
        g.fillRect(0, 0, 4, 8);
        try {
            a.finishDrawing(1);
        } catch (IllegalArgumentException e) {
            log("wrong frame");
        }
        log("first " + a.finishDrawing(0));
        a.start();
        for (int i = 1; i <= 4; i++) {
            g = a.startDrawing(i);
            if (g == null) continue;
            g.setColor(Color.green);
            g.fillRect(4, 0, 4, 8);
            a.finishDrawing(i, new Rectangle[] { new Rectangle(4, 0, 4, 8) });
        }
        long step = a.getAnimationFrameTime(10).getNanoseconds() - a.getAnimationFrameTime(0).getNanoseconds();
        log("ten frames " + step);
    }

    static class Counter extends FrameAccurateAnimation {
        int painted;

        public void paint(Graphics g) {
            painted++;
            g.setColor(painted < 3 ? Color.red : Color.blue);
            g.fillRect(0, 0, getWidth(), getHeight());
        }
    }

    private void custom() throws Exception {
        Counter a = new Counter();
        a.setSize(6, 6);
        show(a, 50, 50);
        a.start();
        while (a.getCompletedFrameCount() < 4) Thread.sleep(5);
        a.stop();
        log("painted " + (a.painted >= 3));
    }

    private static void refused(String what, Image[] images, Dimension d, int[] repeats, int scale, int mode) {
        AnimationParameters p = new AnimationParameters();
        p.repeatCount = repeats;
        p.scaleFactor = scale;
        try {
            ImageFrameAccurateAnimation.getInstance(images, d, p, mode);
            log(what + " accepted");
        } catch (RuntimeException e) {
            log(what + " " + e.getClass().getName());
        }
    }

    private void arguments() {
        Dimension d = new Dimension(4, 4);
        refused("fine", TILES, d, null, 1, 1);
        refused("mode", TILES, d, null, 1, 4);
        refused("empty", new Image[0], d, null, 1, 1);
        refused("hole", new Image[] { null }, d, null, 1, 1);
        refused("null", null, d, null, 1, 1);
        refused("size", TILES, null, null, 1, 1);
        refused("scale", TILES, d, null, 0, 1);
        refused("repeats", TILES, d, new int[] {1}, 1, 1);
        refused("negative", TILES, d, new int[] {0, -1, 0}, 1, 1);
        log("rate " + FrameAccurateAnimation.setDefaultFrameRate(12f) + " "
            + FrameAccurateAnimation.getDefaultFrameRate());
        AnimationParameters p = new AnimationParameters();
        p.repeatCount = new int[] {1, 2, 3};
        ImageFrameAccurateAnimation a = images(p, 2);
        p.repeatCount[0] = 9;
        log("copied " + a.getRepeatCounts()[0] + " " + a.getAnimationParameters());
        log("timer " + FrameAccurateAnimationTimer.getInstance(new Time(1L), new Time(2L)));
        try {
            FrameAccurateAnimationTimer.getInstance(new Time(2L), new Time(2L));
        } catch (IllegalArgumentException e) {
            log("empty window");
        }
    }
}
