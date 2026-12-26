package background;

import java.awt.AlphaComposite;
import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.Rectangle;
import java.awt.event.KeyEvent;
import java.awt.event.KeyListener;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

import javax.media.Player;
import javax.tv.media.AWTVideoSize;
import javax.tv.media.AWTVideoSizeControl;

import org.davic.resources.ResourceClient;
import org.davic.resources.ResourceProxy;
import org.havi.ui.HBackgroundConfigTemplate;
import org.havi.ui.HBackgroundDevice;
import org.havi.ui.HBackgroundImage;
import org.havi.ui.HScreen;
import org.havi.ui.HStillImageBackgroundConfiguration;
import org.havi.ui.event.HBackgroundImageEvent;
import org.havi.ui.event.HBackgroundImageListener;

import testdisc.Film;
import testdisc.PixelText;
import testdisc.TestXlet;

/** A menu on a still background, then a shrunk film, a full one, and the menu again. The right key goes on. */
public class Background extends TestXlet implements KeyListener, ResourceClient, HBackgroundImageListener {
    private static final Rectangle SCREEN = new Rectangle(0, 0, 1920, 1080);
    private static final Rectangle WINDOW = new Rectangle(1200, 120, 640, 360);
    private static final int BAR = 840;

    private volatile String label = "MENU";
    private boolean loaded;
    private int pressed;
    private Component view;

    protected Component content() {
        view = new Component() {
            public void paint(Graphics g) {
                Graphics2D g2 = (Graphics2D) g;
                g2.setComposite(AlphaComposite.Clear);
                g2.fillRect(0, BAR, 1920, 1080 - BAR);
                g2.setComposite(AlphaComposite.Src);
                g2.setColor(new Color(0, 0, 0, 128));
                g2.fillRect(0, BAR, 1920, 1080 - BAR);
                g2.setComposite(AlphaComposite.SrcOver);
                g2.setColor(Color.white);
                PixelText.draw(g2, label, 160, 920, 8);
            }
        };
        view.setBounds(0, 0, 1920, 1080);
        return view;
    }

    private void showBackground() throws Exception {
        HBackgroundDevice device = HScreen.getDefaultHScreen().getDefaultHBackgroundDevice();
        HBackgroundConfigTemplate template = new HBackgroundConfigTemplate();
        template.setPreference(HBackgroundConfigTemplate.STILL_IMAGE, HBackgroundConfigTemplate.REQUIRED);
        HStillImageBackgroundConfiguration still =
                (HStillImageBackgroundConfiguration) device.getBestConfiguration(template);
        device.reserveDevice(this);
        device.setBackgroundConfiguration(still);
        HBackgroundImage picture = new HBackgroundImage(resource("picture.png"));
        synchronized (this) {
            picture.load(this);
            long limit = System.currentTimeMillis() + 5000;
            while (!loaded && System.currentTimeMillis() < limit) {
                wait(500);
            }
        }
        still.displayImage(picture);
    }

    private byte[] resource(String name) throws IOException {
        InputStream in = getClass().getResourceAsStream(name);
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        for (int next = in.read(); next >= 0; next = in.read()) {
            all.write(next);
        }
        return all.toByteArray();
    }

    private synchronized void next(int presses, String then) throws InterruptedException {
        while (pressed < presses) {
            wait();
        }
        label = then;
        view.repaint(0, BAR, 1920, 1080 - BAR);
    }

    protected void test() throws Exception {
        scene.addKeyListener(this);
        try {
            showBackground();
            board.say("background true");
        } catch (Throwable problem) {
            board.say("background false");
        }
        next(1, "SHRUNK FILM");
        Player player = Film.open(0);
        AWTVideoSizeControl size =
                (AWTVideoSizeControl) player.getControl("javax.tv.media.AWTVideoSizeControl");
        size.setSize(new AWTVideoSize(SCREEN, WINDOW));
        player.start();
        board.say("shrunk");
        next(2, "FULL FILM");
        size.setSize(new AWTVideoSize(SCREEN, SCREEN));
        board.say("full");
        next(3, "MENU AGAIN");
        player.stop();
        player.close();
        board.say("closed");
    }

    public synchronized void keyPressed(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.VK_RIGHT) {
            pressed++;
            notifyAll();
        }
    }

    public void keyReleased(KeyEvent event) {
    }

    public void keyTyped(KeyEvent event) {
    }

    public synchronized void imageLoaded(HBackgroundImageEvent event) {
        loaded = true;
        notifyAll();
    }

    public void imageLoadFailed(HBackgroundImageEvent event) {
        board.say("picture failed");
    }

    public boolean requestRelease(ResourceProxy proxy, Object data) {
        return false;
    }

    public void release(ResourceProxy proxy) {
    }

    public void notifyRelease(ResourceProxy proxy) {
    }
}
