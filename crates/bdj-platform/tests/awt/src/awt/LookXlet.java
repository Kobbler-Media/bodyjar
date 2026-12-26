package awt;

import java.awt.*;
import javax.tv.xlet.*;
import org.dvb.ui.DVBBufferedImage;
import org.havi.ui.*;

/** Draws widgets through their looks and prints the pixels as letters. */
public class LookXlet implements Xlet {
    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            icons();
            texts();
            ranges();
            lists();
            entries();
            sizes();
            looks();
        } catch (Throwable t) {
            System.out.println("failed " + t);
            t.printStackTrace();
        }
        System.out.println("ready");
    }

    private void icons() {
        HGraphicButton b = new HGraphicButton(square(4, Color.red), square(4, Color.green),
            square(4, Color.blue), 0, 0, 10, 8);
        b.setForeground(Color.white);
        show("icon normal", b, HState.NORMAL_STATE);
        show("icon focused", b, HState.FOCUSED_STATE);
        show("icon actioned", b, HState.ACTIONED_STATE);
        show("icon disabled", b, HState.DISABLED_FOCUSED_STATE);
        b.setBackground(Color.blue);
        b.setBackgroundMode(HVisible.BACKGROUND_FILL);
        b.setHorizontalAlignment(HVisible.HALIGN_RIGHT);
        show("icon filled", b, HState.NORMAL_STATE);
        b.setResizeMode(HVisible.RESIZE_ARBITRARY);
        show("icon stretched", b, HState.NORMAL_STATE);
        b.setBordersEnabled(false);
        show("icon borderless", b, HState.FOCUSED_STATE);
    }

    private void texts() {
        HStaticText t = new HStaticText("I", 0, 0, 60, 60, new Font("Dialog", Font.BOLD, 14),
            Color.white, Color.blue, new HDefaultTextLayoutManager());
        int[] h = {HVisible.HALIGN_LEFT, HVisible.HALIGN_CENTER, HVisible.HALIGN_RIGHT};
        int[] v = {HVisible.VALIGN_TOP, HVisible.VALIGN_CENTER, HVisible.VALIGN_BOTTOM};
        StringBuffer at = new StringBuffer("text");
        for (int i = 0; i < 3; i++) {
            t.setHorizontalAlignment(h[i]);
            t.setVerticalAlignment(v[2 - i]);
            at.append(ink(t));
        }
        System.out.println(at);
        t.setTextContent("I\n\nI", HState.ALL_STATES);
        t.setVerticalAlignment(HVisible.VALIGN_TOP);
        System.out.println("lines" + ink(t));
        t.setBounds(0, 0, 4, 3);
        t.setTextContent("", HState.NORMAL_STATE);
        t.setBackgroundMode(HVisible.BACKGROUND_FILL);
        show("text filled", t, HState.NORMAL_STATE);
        System.out.println("opaque " + t.isOpaque());
    }

    /** Which third of the widget the ink is centred in, across and down. */
    private String ink(HVisible v) {
        DVBBufferedImage image = draw(v, HState.NORMAL_STATE);
        int left = 99, right = -1, top = 99, bottom = -1;
        for (int y = 0; y < v.getHeight(); y++) {
            for (int x = 0; x < v.getWidth(); x++) {
                if (image.getRGB(x, y) >>> 24 < 128) continue;
                left = Math.min(left, x);
                right = Math.max(right, x);
                top = Math.min(top, y);
                bottom = Math.max(bottom, y);
            }
        }
        return " " + (left + right) / 2 * 3 / v.getWidth() + "," + (top + bottom) / 2 * 3 / v.getHeight();
    }

    private void ranges() {
        HStaticRange r = new HStaticRange(HOrientable.ORIENT_LEFT_TO_RIGHT, 0, 10, 5, 0, 0, 12, 4);
        r.setForeground(Color.white);
        r.setBordersEnabled(false);
        show("range middle", r, HState.NORMAL_STATE);
        r.setOrientation(HOrientable.ORIENT_RIGHT_TO_LEFT);
        r.setValue(0);
        show("range reversed", r, HState.NORMAL_STATE);
        HAdjustableLook look = (HAdjustableLook) r.getLook();
        System.out.println("hit " + look.hitTest(r, new Point(11, 1)) + " " + look.hitTest(r, new Point(0, 1))
            + " " + look.hitTest(r, new Point(12, 1)) + " " + look.getValue(r, new Point(0, 1)));
    }

    private void lists() {
        HListElement[] items = {
            new HListElement(square(2, Color.red), null),
            new HListElement(square(2, Color.green), null),
            new HListElement(square(2, Color.blue), null),
        };
        HListGroup l = new HListGroup(items, 0, 0, 6, 12);
        l.setForeground(Color.white);
        l.setBordersEnabled(false);
        l.setItemSelected(1, true);
        show("list top", l, HState.FOCUSED_STATE);
        l.setCurrentItem(2);
        System.out.println("scrolled " + l.getScrollPosition());
        show("list scrolled", l, HState.NORMAL_STATE);
        HListGroupLook look = (HListGroupLook) l.getLook();
        System.out.println("list hit " + look.hitTest(l, new Point(1, 1)) + " " + look.hitTest(l, new Point(1, 7))
            + " " + look.hitTest(l, new Point(1, 12)) + " visible " + look.getNumVisible(l));
        Dimension d = l.getPreferredSize();
        System.out.println("list size " + d.width + "x" + d.height);
    }

    private void entries() {
        HSinglelineEntry e = new HSinglelineEntry(0, 0, 5, 4, 8);
        e.setForeground(Color.white);
        e.setBordersEnabled(false);
        show("entry idle", e, HState.NORMAL_STATE);
        e.setEditMode(true);
        show("entry editing", e, HState.NORMAL_STATE);
        HMultilineEntry m = new HMultilineEntry("ab ab ab", 0, 0, 40, 200, 80, new Font("Dialog", Font.PLAIN, 20),
            Color.white);
        HMultilineEntryLook look = (HMultilineEntryLook) m.getLook();
        System.out.println("breaks " + join(look.getSoftLineBreakPositions(m)));
        m.setCaretCharPosition(1);
        m.caretNextLine();
        System.out.print("caret " + m.getCaretCharPosition());
        m.caretNextLine();
        m.caretNextLine();
        System.out.print(" " + m.getCaretCharPosition());
        m.caretPreviousLine();
        System.out.println(" " + m.getCaretCharPosition());
    }

    private void sizes() {
        HStaticIcon i = new HStaticIcon(square(4, Color.red));
        System.out.println("icon size " + size(i.getMinimumSize()) + " " + size(i.getPreferredSize()) + " "
            + size(i.getMaximumSize()));
        i.setDefaultSize(new Dimension(30, HVisible.NO_DEFAULT_HEIGHT));
        System.out.println("default size " + size(i.getPreferredSize()));
    }

    private void looks() {
        HStaticIcon i = new HStaticIcon();
        try {
            i.setLook(new HTextLook());
            System.out.println("text look accepted");
        } catch (Exception e) {
            System.out.println("look refused " + (e instanceof HInvalidLookException));
        }
        HGraphicLook mine = new HGraphicLook();
        HGraphicButton.setDefaultLook(mine);
        System.out.println("default look " + (new HGraphicButton().getLook() == mine) + " "
            + (new HStaticIcon().getLook() == mine) + " " + (new HStaticIcon().getLook() == i.getLook()));
    }

    static String size(Dimension d) { return d.width + "x" + d.height; }

    static String join(int[] all) {
        StringBuffer b = new StringBuffer();
        for (int i = 0; i < all.length; i++) b.append(i == 0 ? "" : ",").append(all[i]);
        return b.toString();
    }

    static Image square(int size, Color c) {
        DVBBufferedImage image = new DVBBufferedImage(size, size);
        Graphics g = image.getGraphics();
        g.setColor(c);
        g.fillRect(0, 0, size, size);
        g.dispose();
        return image;
    }

    private DVBBufferedImage draw(HVisible v, int state) {
        DVBBufferedImage image = new DVBBufferedImage(v.getWidth(), v.getHeight());
        Graphics g = image.getGraphics();
        v.getLook().showLook(g, v, state);
        g.dispose();
        return image;
    }

    private void show(String name, HVisible v, int state) {
        DVBBufferedImage image = draw(v, state);
        StringBuffer out = new StringBuffer("== " + name + "\n");
        for (int y = 0; y < v.getHeight(); y++) {
            for (int x = 0; x < v.getWidth(); x++) out.append(letter(image.getRGB(x, y)));
            out.append('\n');
        }
        System.out.print(out);
    }

    private static char letter(int argb) {
        switch (argb) {
            case 0: return '.';
            case 0xFFFF0000: return 'R';
            case 0xFF00FF00: return 'G';
            case 0xFF0000FF: return 'B';
            case 0xFFFFFFFF: return 'W';
            default: return '?';
        }
    }
}
