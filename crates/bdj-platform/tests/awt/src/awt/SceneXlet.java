package awt;

import java.awt.*;
import java.awt.event.*;
import java.awt.image.ImageObserver;
import java.io.*;
import javax.tv.xlet.*;
import java.net.URL;
import org.dvb.ui.DVBBufferedImage;
import org.dvb.ui.FontFactory;
import org.dvb.ui.FontNotAvailableException;
import org.havi.ui.*;

/** Plain AWT inside an HScene; the first argument picks the scenario. */
public class SceneXlet implements Xlet {
    static HScene scene;
    static Box back, front;

    static class Box extends Component {
        final String name;
        final Color color;

        Box(String name, Color color, int x, int y, int w, int h) {
            this.name = name;
            this.color = color;
            setBounds(x, y, w, h);
        }

        public void paint(Graphics g) {
            Rectangle c = g.getClipBounds();
            log("paint " + name + " " + c.x + "," + c.y + "," + c.width + "," + c.height
                + " " + EventQueue.isDispatchThread());
            g.setColor(color);
            g.fillRect(0, 0, getWidth(), getHeight());
        }
    }

    static class Keys implements KeyListener {
        final String name;

        Keys(String name) { this.name = name; }

        public void keyPressed(KeyEvent e) { show("pressed", e); }
        public void keyTyped(KeyEvent e) { show("typed", e); }
        public void keyReleased(KeyEvent e) { show("released", e); }

        private void show(String what, KeyEvent e) {
            log(name + " " + what + " " + e.getKeyCode() + " " + (int) e.getKeyChar());
        }
    }

    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() throws XletStateChangeException {
        String mode = Mode.next;
        scene = HSceneFactory.getInstance().getDefaultHScene();
        try {
            if (mode.equals("boxes")) boxes();
            else if (mode.equals("keys")) keys();
            else if (mode.equals("images")) images();
            else if (mode.equals("queue")) queue();
            else if (mode.equals("direct")) direct();
            else if (mode.equals("garbage")) garbage();
            else if (mode.equals("layout")) layout();
            else if (mode.equals("fonts")) fonts();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private void boxes() {
        back = new Box("back", Color.red, 10, 10, 40, 40);
        front = new Box("front", Color.blue, 30, 30, 40, 40);
        scene.add(front);
        scene.add(back);
        scene.setVisible(true);
    }

    public static void swap() { scene.popToFront(back); }
    public static void hideFront() { front.setVisible(false); }
    public static void nudge() { back.repaint(5, 5, 10, 10); }
    public static void hideScene() { scene.setVisible(false); }
    public static void moveBack() { back.setLocation(100, 100); }

    private void keys() {
        back = new Box("back", Color.red, 0, 0, 10, 10);
        front = new Box("front", Color.blue, 20, 0, 10, 10);
        back.addKeyListener(new Keys("back"));
        front.addKeyListener(new Keys("front"));
        FocusListener f = new FocusListener() {
            public void focusGained(FocusEvent e) { log("gained " + ((Box) e.getComponent()).name); }
            public void focusLost(FocusEvent e) { log("lost " + ((Box) e.getComponent()).name); }
        };
        back.addFocusListener(f);
        front.addFocusListener(f);
        scene.add(back);
        scene.add(front);
        scene.setVisible(true);
        back.requestFocus();
    }

    public static void focusFront() { front.requestFocus(); }

    private void images() throws Exception {
        Toolkit tk = Toolkit.getDefaultToolkit();
        File f = new File("/bd/pic.png");
        byte[] data = new byte[(int) f.length()];
        DataInputStream in = new DataInputStream(new FileInputStream(f));
        in.readFully(data);
        in.close();

        Image fromBytes = tk.createImage(data);
        Image fromPath = tk.getImage(f.getPath());
        Image broken = tk.createImage(new byte[] {1, 2, 3});
        MediaTracker t = new MediaTracker(scene);
        t.addImage(fromBytes, 0);
        t.addImage(fromPath, 0);
        t.addImage(broken, 1);
        t.waitForID(0);
        log("good " + t.checkID(0) + " " + t.isErrorID(0) + " " + t.statusID(0, false));
        t.waitForAll();
        log("bad " + t.checkID(1) + " " + t.isErrorID(1));
        log("size " + fromBytes.getWidth(null) + "x" + fromPath.getHeight(null) + " " + broken.getWidth(null));
        log("cached " + (tk.getImage(f.getPath()) == fromPath));

        final Image watched = tk.createImage(data);
        final boolean[] done = new boolean[1];
        ImageObserver o = new ImageObserver() {
            public boolean imageUpdate(Image i, int flags, int x, int y, int w, int h) {
                if ((flags & ALLBITS) == 0) return true;
                synchronized (done) {
                    done[0] = true;
                    done.notifyAll();
                }
                log("observed " + (i == watched) + " " + w + "x" + h);
                return false;
            }
        };
        DVBBufferedImage b = new DVBBufferedImage(2, 2);
        Graphics g = b.getGraphics();
        if (!g.drawImage(watched, 0, 0, o)) {
            synchronized (done) {
                while (!done[0]) done.wait(5000);
            }
        } else {
            log("observed true 2x2");
        }
        log("drawn " + g.drawImage(watched, 0, 0, null) + " " + Integer.toHexString(b.getRGB(1, 0)));
        log("scaled " + watched.getScaledInstance(4, -1, Image.SCALE_FAST).getHeight(null));
    }

    private void queue() throws Exception {
        final StringBuffer order = new StringBuffer();
        for (int i = 0; i < 3; i++) {
            final int n = i;
            EventQueue.invokeLater(new Runnable() { public void run() { order.append(n); } });
        }
        EventQueue.invokeAndWait(new Runnable() {
            public void run() { order.append(EventQueue.isDispatchThread() ? "in" : "out"); }
        });
        log("order " + order + " " + EventQueue.isDispatchThread());
        try {
            EventQueue.invokeAndWait(new Runnable() { public void run() { throw new IllegalStateException("x"); } });
        } catch (java.lang.reflect.InvocationTargetException e) {
            log("wrapped " + e.getTargetException());
        }
    }

    /** What most menus do: paint outside the event queue, straight to the screen. */
    private void direct() {
        Component canvas = new Component() {};
        canvas.setBounds(5, 5, 20, 20);
        scene.add(canvas);
        scene.setVisible(true);
        Graphics2D g = (Graphics2D) canvas.getGraphics();
        g.setColor(Color.red);
        g.fillRect(0, 0, 99, 99);
        DVBBufferedImage buffer = new DVBBufferedImage(20, 20);
        Graphics b = buffer.getGraphics();
        b.setColor(Color.green);
        b.fillRect(0, 0, 10, 20);
        b.dispose();
        g.setComposite(AlphaComposite.Src);
        g.drawImage(buffer, 0, 0, 40, 40, 0, 0, 40, 40, null);
        Toolkit.getDefaultToolkit().sync();
        g.dispose();
    }

    private void fonts() throws Exception {
        FontFactory disc = new FontFactory();
        Font f = disc.createFont("Menu", Font.BOLD, 40);
        FontMetrics fm = scene.getFontMetrics(f);
        log("menu " + f.getName() + " " + (fm.charWidth('i') == fm.charWidth('M')) + " "
            + (fm.stringWidth("iM") == 2 * fm.charWidth('i')));
        try {
            disc.createFont("Nope", Font.PLAIN, 10);
        } catch (Exception e) {
            log("missing " + (e instanceof FontNotAvailableException));
        }
        FontFactory file = new FontFactory(new URL("file:/bd/BDMV/AUXDATA/00001.ttf"));
        log("file " + file.createFont("Liberation Mono", Font.PLAIN, 12).getSize());

        DVBBufferedImage image = new DVBBufferedImage(60, 60);
        Graphics g = image.getGraphics();
        g.setFont(f);
        g.setColor(Color.red);
        g.drawString("I", 10, 50);
        int top = 60, bottom = 0, ink = 0;
        for (int y = 0; y < 60; y++) {
            for (int x = 0; x < 60; x++) {
                int p = image.getRGB(x, y);
                if (p >>> 24 == 0) continue;
                if ((p & 0xFFFFFF) != 0xFF0000) log("wrong ink " + Integer.toHexString(p));
                ink++;
                top = Math.min(top, y);
                bottom = Math.max(bottom, y);
            }
        }
        log("ink " + (ink > 50) + " baseline " + bottom + " rise " + (bottom - top > 20));
    }

    private void garbage() throws Exception {
        for (int i = 0; i < 120; i++) {
            // The collector runs once the test is waiting too.
            Thread.sleep(2);
            DVBBufferedImage image = new DVBBufferedImage(960, 540);
            image.createGraphics().fillRect(0, 0, 1, 1);
        }
    }

    private void layout() {
        Container c = new Container();
        c.setBounds(0, 0, 100, 60);
        c.setLayout(new BorderLayout(2, 2));
        Component[] cs = new Component[5];
        String[] at = {BorderLayout.NORTH, BorderLayout.SOUTH, BorderLayout.WEST, BorderLayout.EAST,
            BorderLayout.CENTER};
        for (int i = 0; i < 5; i++) {
            cs[i] = new Component() { public Dimension getPreferredSize() { return new Dimension(10, 8); } };
            c.add(cs[i], at[i]);
        }
        scene.add(c);
        c.validate();
        for (int i = 0; i < 5; i++) log(at[i] + " " + show(cs[i]));
        c.removeAll();
        c.setLayout(new GridLayout(2, 0, 4, 4));
        for (int i = 0; i < 4; i++) c.add(cs[i]);
        c.validate();
        for (int i = 0; i < 4; i++) log("grid" + i + " " + show(cs[i]));
        c.removeAll();
        c.setLayout(new FlowLayout(FlowLayout.LEFT, 3, 1));
        for (int i = 0; i < 4; i++) c.add(cs[i]);
        c.validate();
        log("flow " + show(cs[3]));
        log("at " + (c.getComponentAt(4, 2) == cs[0]) + " " + (c.getComponentAt(99, 59) == c)
            + " " + (cs[0].getParent() == c) + " " + c.getComponentCount());
    }

    private static String show(Component c) {
        Rectangle r = c.getBounds();
        return r.x + "," + r.y + "," + r.width + "," + r.height;
    }
}
