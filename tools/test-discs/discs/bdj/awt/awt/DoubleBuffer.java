package awt;

import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.awt.Image;
import java.awt.event.KeyEvent;
import java.awt.event.KeyListener;

import testdisc.PixelText;
import testdisc.TestXlet;

/** A component that paints itself into an off-screen image and moves a tile with the arrow keys. */
public class DoubleBuffer extends TestXlet {
    protected Component content() {
        return new Grid();
    }

    protected void test() {
        scene.getComponent(0).requestFocus();
    }

    private final class Grid extends Component implements KeyListener {
        private Image buffer;
        private int column;
        private int row;

        Grid() {
            setBounds(260, 140, 1400, 800);
            addKeyListener(this);
        }

        public void update(Graphics g) {
            paint(g);
        }

        public synchronized void paint(Graphics g) {
            if (buffer == null) {
                buffer = createImage(getWidth(), getHeight());
            }
            Graphics b = buffer.getGraphics();
            b.setColor(new Color(16, 24, 64));
            b.fillRect(0, 0, getWidth(), getHeight());
            for (int y = 0; y < 4; y++) {
                for (int x = 0; x < 7; x++) {
                    boolean here = x == column && y == row;
                    b.setColor(here ? new Color(250, 200, 40) : new Color(48, 72, 160));
                    b.fillRect(x * 200 + 10, y * 200 + 10, 180, 180);
                    b.setColor(here ? Color.black : Color.white);
                    PixelText.draw(b, x + "," + y, x * 200 + 55, y * 200 + 82, 5);
                }
            }
            b.setColor(new Color(40, 180, 90));
            b.drawRect(4, 4, getWidth() - 9, getHeight() - 9);
            b.drawLine(0, 0, getWidth() - 1, getHeight() - 1);
            b.setClip(1210, 610, 90, 90);
            b.fillOval(1210, 610, 180, 180);
            b.dispose();
            g.drawImage(buffer, 0, 0, this);
        }

        public void keyPressed(KeyEvent event) {
            switch (event.getKeyCode()) {
                case KeyEvent.VK_LEFT: column = (column + 6) % 7; break;
                case KeyEvent.VK_RIGHT: column = (column + 1) % 7; break;
                case KeyEvent.VK_UP: row = (row + 3) % 4; break;
                case KeyEvent.VK_DOWN: row = (row + 1) % 4; break;
                case KeyEvent.VK_ENTER: board.say("enter " + column + "," + row); return;
                default: return;
            }
            board.say("tile " + column + "," + row);
            repaint();
        }

        public void keyReleased(KeyEvent event) {
        }

        public void keyTyped(KeyEvent event) {
        }
    }
}
