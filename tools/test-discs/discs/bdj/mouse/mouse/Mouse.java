package mouse;

import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.event.MouseMotionListener;

import testdisc.PixelText;
import testdisc.TestXlet;

/** Tiles driven by scene-wide listeners, each also with a listener of its own that only traces. */
public class Mouse extends TestXlet {
    private final Tile[] tiles = new Tile[3];
    private int current = -1;

    protected Component content() {
        return null;
    }

    protected void test() {
        for (int i = 0; i < tiles.length; i++) {
            tiles[i] = new Tile(i);
            scene.add(tiles[i]);
        }
        Pointer pointer = new Pointer();
        scene.addMouseListener(pointer);
        scene.addMouseMotionListener(pointer);
        scene.requestFocus();
        scene.repaint();
    }

    private final class Pointer extends MouseAdapter implements MouseMotionListener {
        private int tileAt(MouseEvent event) {
            for (int i = 0; i < tiles.length; i++) {
                if (tiles[i].getBounds().contains(event.getX(), event.getY())) {
                    return i;
                }
            }
            return -1;
        }

        public void mouseMoved(MouseEvent event) {
            int tile = tileAt(event);
            if (tile != current) {
                current = tile;
                board.say("over " + tile);
                scene.repaint();
            }
        }

        public void mouseDragged(MouseEvent event) {
        }

        public void mouseClicked(MouseEvent event) {
            int tile = tileAt(event);
            board.say("click " + event.getX() + "," + event.getY() + " tile " + tile);
            if (tile >= 0) {
                tiles[tile].clicks++;
                scene.repaint();
            }
        }
    }

    private final class Tile extends Component {
        private final int number;
        private int clicks;

        Tile(final int number) {
            this.number = number;
            setBounds(200 + 540 * number, 400, 440, 280);
            addMouseListener(new MouseAdapter() {
                public void mouseEntered(MouseEvent event) {
                    System.out.println("TRACE component " + number + " entered");
                }

                public void mouseExited(MouseEvent event) {
                    System.out.println("TRACE component " + number + " exited");
                }

                public void mouseClicked(MouseEvent event) {
                    System.out.println("TRACE component " + number + " clicked " + event.getX() + "," + event.getY());
                }
            });
        }

        public void paint(Graphics g) {
            boolean inside = number == current;
            g.setColor(inside ? new Color(250, 200, 40) : new Color(48, 72, 160));
            g.fillRect(0, 0, getWidth(), getHeight());
            g.setColor(inside ? Color.black : Color.white);
            PixelText.draw(g, "CLICKS " + clicks, 60, 120, 5);
        }
    }
}
