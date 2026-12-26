package basics;

import java.awt.*;
import java.awt.event.*;
import javax.tv.xlet.*;
import org.dvb.ui.DVBBufferedImage;
import org.havi.ui.*;
import org.havi.ui.event.*;

/** A menu of a title, three buttons and a picture that prints what it hears. */
public class MenuXlet implements Xlet {
    static final Font FONT = new Font("Dialog", Font.PLAIN, 24);
    static HStaticIcon picture;

    public static void print(String s) { System.out.println(s); }

    public static void repaintFrame() {
        Graphics g = picture.getGraphics();
        picture.paint(g);
        g.dispose();
        Toolkit.getDefaultToolkit().sync();
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        HStaticText title = new HStaticText("MENU", 100, 50, 200, 40);
        title.setFont(FONT);
        title.setForeground(Color.white);
        HTextButton[] buttons = {button("PLAY", 150), button("STOP", 250), button("EXIT", 350)};
        link(buttons);
        buttons[0].addHActionListener(new Act());
        buttons[0].addKeyListener(new KeyRep());

        DVBBufferedImage image = new DVBBufferedImage(120, 120);
        Graphics g = image.getGraphics();
        g.setColor(new Color(0, 0, 7));
        g.fillRect(0, 0, 120, 120);
        g.dispose();
        picture = new HStaticIcon(image, 500, 150, 120, 120);
        picture.setBordersEnabled(false);

        scene.add(title);
        for (int i = 0; i < buttons.length; i++) scene.add(buttons[i]);
        scene.add(picture);
        buttons[0].requestFocus();
        scene.setVisible(true);
    }

    public void startXlet() throws XletStateChangeException { print("ready"); }
    public void pauseXlet() {}
    public void destroyXlet(boolean unconditional) throws XletStateChangeException { print("destroy"); }

    private static HTextButton button(String label, int y) {
        HTextButton b = new HTextButton(label, 100, y, 300, 60);
        b.setActionCommand(label);
        b.setFont(FONT);
        b.setForeground(Color.yellow);
        b.addHFocusListener(new Rep(label));
        return b;
    }

    /** The arrows cycle through the buttons, whichever way they are laid out. */
    private static void link(HTextButton[] all) {
        for (int i = 0; i < all.length; i++) {
            HTextButton before = all[(i + all.length - 1) % all.length];
            HTextButton after = all[(i + 1) % all.length];
            all[i].setFocusTraversal(before, after, before, after);
        }
    }

    static class Rep implements HFocusListener {
        private final String label;

        Rep(String label) { this.label = label; }

        public void focusLost(FocusEvent e) { print("focus:lost:" + label); }
        public void focusGained(FocusEvent e) { print("focus:gained:" + label); }
    }

    static class Act implements HActionListener {
        public void actionPerformed(ActionEvent e) { print("action:" + e.getActionCommand()); }
    }

    /** Reports one letter; when the rest of an arrow key arrives depends on the focus change. */
    static class KeyRep implements HKeyListener {
        public void keyPressed(KeyEvent e) { if (e.getKeyCode() == KeyEvent.VK_A) print("key:A"); }
        public void keyReleased(KeyEvent e) { if (e.getKeyCode() == KeyEvent.VK_A) print("released:A"); }
        public void keyTyped(KeyEvent e) { if (e.getKeyChar() == 'A') print("typed:A"); }
    }
}
