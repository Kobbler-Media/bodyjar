package pointer;

import java.awt.*;
import java.awt.event.*;
import javax.tv.xlet.*;
import org.havi.ui.*;

/** A menu that only reads keys and paints its own highlight; the mode picks how. */
public class KeyMenu extends Component implements Xlet, KeyListener, Runnable {
    static final int POPUP = 461;
    static final Color GOLD = new Color(240, 200, 40);
    static final Color BLUE = new Color(40, 70, 160);

    private String mode;
    private Rectangle[] items;
    private int cols, selected, frame;
    private boolean open = true;
    private volatile boolean isPainted;
    private Component sprite;

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        mode = Mode.next;
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        layOut();
        setBounds(0, 0, 1920, 1080);
        addKeyListener(this);
        if (is("sprite")) {
            sprite = new Component() {
                public void paint(Graphics g) {
                    g.setColor(GOLD);
                    g.fillPolygon(new int[] {0, 30, 0}, new int[] {0, 20, 40}, 3);
                }
            };
            sprite.setBounds(items[0].x - 50, items[0].y + 20, 30, 40);
            scene.add(sprite);
        }
        scene.add(this);
        scene.setVisible(true);
        requestFocus();
        for (int i = 0; i < items.length; i++) {
            Rectangle r = items[i];
            Mode.log("item " + r.x + " " + r.y + " " + r.width + " " + r.height + " " + enabled(i));
        }
        if (is("animated")) new Thread(this).start();
        try {
            while (!isPainted) Thread.sleep(2);
        } catch (InterruptedException e) {
            return;
        }
        Mode.log("ready");
    }

    private boolean is(String name) { return mode.equals(name); }

    private void layOut() {
        boolean isBar = is("bar");
        boolean isList = is("list") || is("disabled");
        cols = isBar ? 4 : isList ? 1 : 4;
        int rows = isBar ? 1 : isList ? 6 : 3;
        items = new Rectangle[cols * rows];
        if (is("labels")) {
            // Columns and rows at all distances from each other.
            int[] x = {200, 480, 790, 1140}, y = {480, 568, 690};
            for (int i = 0; i < items.length; i++) {
                items[i] = new Rectangle(x[i % cols], y[i / cols], 270 - i % 3 * 5, 80);
            }
            return;
        }
        for (int i = 0; i < items.length; i++) {
            int w = isBar || isList ? 280 : 260, h = isList ? 60 : 80;
            items[i] = new Rectangle(200 + i % cols * 380, (isBar ? 900 : 480) + i / cols * (h + 30), w, h);
        }
    }

    private String label(int i) {
        String letter = String.valueOf((char) ('A' + i));
        return is("labels") ? "Item of width".substring(0, 1 + i) + letter : "Item " + letter;
    }

    private boolean enabled(int i) { return !is("disabled") || i != 2 && i != 4; }

    public void keyTyped(KeyEvent e) {}
    public void keyReleased(KeyEvent e) {}

    public void keyPressed(KeyEvent e) {
        int key = e.getKeyCode();
        Mode.log("key " + key);
        if (key == POPUP) {
            if (is("popup")) {
                open = !open;
                repaint();
            }
            Mode.log("popup");
            return;
        }
        if (key == KeyEvent.VK_ENTER) {
            Mode.log("selected " + selected);
            return;
        }
        final int to = step(key);
        if (to == selected) return;
        if (is("slow")) {
            selected = to;
            new Thread() {
                public void run() {
                    try {
                        Thread.sleep(150);
                    } catch (InterruptedException e) {
                        return;
                    }
                    KeyMenu.this.repaint();
                }
            }.start();
            return;
        }
        Rectangle old = items[selected], now = items[to];
        selected = to;
        if (is("sprite")) {
            sprite.setLocation(now.x - 50, now.y + 20);
            return;
        }
        repaint(old.x - 20, old.y - 20, old.width + 40, old.height + 40);
        repaint(now.x - 20, now.y - 20, now.width + 40, now.height + 40);
    }

    private int step(int key) {
        int dx = key == KeyEvent.VK_RIGHT ? 1 : key == KeyEvent.VK_LEFT ? -1 : 0;
        int dy = key == KeyEvent.VK_DOWN ? 1 : key == KeyEvent.VK_UP ? -1 : 0;
        int rows = items.length / cols, x = selected % cols, y = selected / cols;
        do {
            x += dx;
            y += dy;
            if (is("wrap")) {
                x = (x + cols) % cols;
                y = (y + rows) % rows;
            }
            if (x < 0 || y < 0 || x >= cols || y >= rows) return selected;
        } while (!enabled(y * cols + x));
        return y * cols + x;
    }

    /** Something always moves behind and beside the items. */
    public void run() {
        try {
            while (true) {
                Thread.sleep(40);
                frame++;
                repaint(200, 60, 1400, 160);
            }
        } catch (InterruptedException e) {
        }
    }

    public void paint(Graphics g) {
        if (!open) return;
        g.setFont(new Font("SansSerif", Font.PLAIN, 36));
        if (is("animated")) {
            for (int i = 0; i < 28; i++) {
                g.setColor(new Color(60 + (i * 31 + frame * 17) % 180, 90, 60 + (i * 13 + frame * 29) % 180));
                g.fillRect(200 + i * 50, 60, 50, 160);
            }
        }
        for (int i = 0; i < items.length; i++) {
            Rectangle r = items[i];
            boolean on = i == selected && sprite == null;
            int grow = on && is("grow") ? 14 : 0;
            if (!is("bar") && !is("sprite")) {
                g.setColor(on ? GOLD : BLUE);
                g.fillRect(r.x - grow, r.y - grow, r.width + 2 * grow, r.height + 2 * grow);
                on = on && is("grow");
            }
            g.setColor(on ? is("bar") ? GOLD : Color.black : enabled(i) ? Color.white : Color.gray);
            g.drawString(label(i), r.x + 20, r.y + r.height - 20);
        }
        isPainted = true;
    }
}
