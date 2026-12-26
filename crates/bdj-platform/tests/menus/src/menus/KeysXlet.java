package menus;

import java.awt.EventQueue;
import java.awt.event.*;
import javax.tv.xlet.*;
import org.bluray.system.RegisterAccess;
import org.havi.ui.*;
import org.havi.ui.event.*;

public class KeysXlet implements Xlet {
    public static void print(String s) { System.out.println("ky:" + s); }

    public void initXlet(XletContext context) throws XletStateChangeException {
        try {
            print("world:psr31:" + Integer.toHexString(RegisterAccess.getInstance().getPSR(31)));
            HScene scene = HSceneFactory.getInstance().getDefaultHScene();
            HTextButton a = new HTextButton("A", 0, 0, 100, 40);
            HTextButton b = new HTextButton("B", 0, 50, 100, 40);
            watch(a, "a");
            watch(b, "b");
            a.setFocusTraversal(null, b, null, null);
            b.setFocusTraversal(a, null, null, null);
            scene.add(a);
            scene.add(b);
            a.requestFocus();
            scene.setVisible(true);
            settle();
            print("done");
        } catch (Throwable e) {
            print("error:" + e.getClass().getName() + ":" + e.getMessage());
        }
    }

    private static void settle() throws Exception {
        EventQueue.invokeAndWait(new Runnable() { public void run() {} });
    }

    public void startXlet() throws XletStateChangeException {}
    public void pauseXlet() {}
    public void destroyXlet(boolean force) throws XletStateChangeException {}

    static class FocusRep implements HFocusListener {
        final String tag;

        FocusRep(String tag) { this.tag = tag; }

        public void focusGained(FocusEvent e) { print("gained " + tag + " " + e.getID()); }
        public void focusLost(FocusEvent e) { print("lost " + tag + " " + e.getID()); }
    }

    private static void watch(HTextButton b, String tag) {
        b.setActionCommand(b.getTextContent(HState.NORMAL_STATE));
        b.addHFocusListener(new FocusRep(tag));
        b.addKeyListener(new KeyRep(tag));
        b.addHActionListener(new ActRep());
    }

    static class KeyRep implements HKeyListener {
        final String tag;

        KeyRep(String tag) { this.tag = tag; }

        public void keyPressed(KeyEvent e) { show(e); }
        public void keyReleased(KeyEvent e) { show(e); }
        public void keyTyped(KeyEvent e) { print("typed " + tag + " " + e.getKeyChar()); }

        private void show(KeyEvent e) { print("key " + tag + " " + e.getID() + " " + e.getKeyCode()); }
    }

    static class ActRep implements HActionListener {
        public void actionPerformed(ActionEvent e) { print("action " + e.getActionCommand()); }
    }
}
