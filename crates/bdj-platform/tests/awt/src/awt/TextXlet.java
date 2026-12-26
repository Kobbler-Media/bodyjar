package awt;

import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics;
import java.awt.Insets;
import javax.tv.xlet.*;
import org.dvb.ui.*;
import org.havi.ui.*;

/** Where DVBTextLayoutManager puts its ink. */
public class TextXlet implements Xlet {
    private static final int WIDTH = 120;
    private static final int HEIGHT = 90;

    private final DVBTextLayoutManager layout = new DVBTextLayoutManager();
    private final HStaticText owner = new HStaticText("", 0, 0, WIDTH, HEIGHT,
        new Font("Dialog", Font.BOLD, 14), Color.white, Color.black, layout);
    private String overflow = "";
    /** Of the last render: the first inked column, and the first row of every run of inked rows. */
    private int left;
    private int[] rows = new int[HEIGHT];
    private int lines;

    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            layout.addTextOverflowListener(new TextOverflowListener() {
                public void notifyTextOverflow(String text, HVisible v, boolean wide, boolean tall) {
                    overflow += (wide ? "w" : "") + (tall ? "h" : "") + (v == owner);
                }
            });
            alignment();
            wrapping();
            spacing();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private void render(String text, Insets insets) {
        overflow = "";
        DVBBufferedImage image = new DVBBufferedImage(WIDTH, HEIGHT);
        Graphics g = image.createGraphics();
        g.setFont(owner.getFont());
        g.setColor(Color.white);
        layout.render(text, g, owner, insets);
        left = WIDTH;
        lines = 0;
        boolean inked = false;
        for (int y = 0; y < HEIGHT; y++) {
            int first = 0;
            while (first < WIDTH && image.getRGB(first, y) >>> 24 == 0) first++;
            if (first < WIDTH && !inked) rows[lines++] = y;
            inked = first < WIDTH;
            left = Math.min(left, first);
        }
        g.dispose();
    }

    private void render(String text) {
        render(text, new Insets(0, 0, 0, 0));
    }

    private void alignment() {
        int[][] at = {
            {DVBTextLayoutManager.HORIZONTAL_START_ALIGN, DVBTextLayoutManager.VERTICAL_START_ALIGN},
            {DVBTextLayoutManager.HORIZONTAL_CENTER, DVBTextLayoutManager.VERTICAL_CENTER},
            {DVBTextLayoutManager.HORIZONTAL_END_ALIGN, DVBTextLayoutManager.VERTICAL_END_ALIGN},
        };
        String thirds = "";
        for (int i = 0; i < at.length; i++) {
            layout.setHorizontalAlign(at[i][0]);
            layout.setVerticalAlign(at[i][1]);
            render("I");
            thirds += " " + left * 3 / WIDTH + rows[0] * 3 / HEIGHT;
        }
        log("aligned" + thirds);
        layout.setHorizontalAlign(DVBTextLayoutManager.HORIZONTAL_START_ALIGN);
        layout.setVerticalAlign(DVBTextLayoutManager.VERTICAL_START_ALIGN);
    }

    private void wrapping() {
        render("WWW WWW WWW WWW WWW");
        log("wrapped " + (lines > 1) + " " + overflow);
        layout.setTextWrapping(false);
        render("WWW WWW WWW WWW WWW");
        log("unwrapped " + lines + " " + overflow);
        render("I\nI\nI");
        log("newlines " + lines + " " + overflow);
        render("I\nI\nI\nI\nI\nI\nI\nI");
        log("tall " + overflow);
        layout.setTextWrapping(true);
    }

    private void spacing() {
        layout.setLineSpace(30);
        render("I\nI");
        log("line space " + (rows[1] - rows[0]));
        int plain = left;
        int top = rows[0];
        render("I", new Insets(7, 20, 0, 0));
        log("insets " + (left - plain) + " " + (rows[0] - top));
        layout.setInsets(new Insets(1, 2, 0, 0));
        render("I", new Insets(7, 20, 0, 0));
        log("both insets " + (left - plain) + " " + (rows[0] - top));
        layout.setInsets(new Insets(0, 0, 0, 0));
        layout.setHorizontalAlign(DVBTextLayoutManager.HORIZONTAL_END_ALIGN);
        render("II");
        int before = left;
        layout.setLetterSpace(10 * 256);
        render("II");
        log("letter space " + (before - left));
    }
}
