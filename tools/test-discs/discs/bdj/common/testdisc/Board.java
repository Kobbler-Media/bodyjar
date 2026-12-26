package testdisc;

import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.util.Vector;

/** Traces lines to standard output and shows the newest ones on screen. */
public class Board extends Component {
    private static final int VISIBLE = 14;
    private final Vector lines = new Vector();
    private final String title;

    public Board(String title) {
        this.title = title;
        setBounds(0, 0, 1920, 1080);
    }

    public void say(String line) {
        synchronized (lines) {
            lines.addElement(line);
        }
        System.out.println("TRACE " + line);
        repaint();
    }

    public void fail(String where, Throwable problem) {
        say(where + " threw " + shortName(problem));
        problem.printStackTrace();
    }

    public static String shortName(Object object) {
        String name = object.getClass().getName();
        return name.substring(name.lastIndexOf('.') + 1);
    }

    public void paint(Graphics g) {
        g.setColor(new Color(16, 24, 64));
        g.fillRect(100, 60, 1720, 960);
        g.setColor(new Color(250, 200, 40));
        PixelText.draw(g, title, 140, 90, 8);
        g.setColor(new Color(235, 235, 235));
        synchronized (lines) {
            int first = Math.max(0, lines.size() - VISIBLE);
            for (int i = first; i < lines.size(); i++) {
                PixelText.draw(g, (String) lines.elementAt(i), 140, 190 + 58 * (i - first), 5);
            }
        }
    }
}
