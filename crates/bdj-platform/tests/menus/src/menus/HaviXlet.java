package menus;

import java.awt.EventQueue;
import java.awt.event.*;
import javax.tv.xlet.*;
import org.bluray.system.RegisterAccess;
import org.havi.ui.*;
import org.havi.ui.event.*;

public class HaviXlet implements Xlet {
    public static void print(String s) { System.out.println("hv:" + s); }

    public void initXlet(XletContext context) throws XletStateChangeException {
        try {
            print("world:psr31:" + Integer.toHexString(RegisterAccess.getInstance().getPSR(31)));
            HScene scene = HSceneFactory.getInstance().getDefaultHScene();
            HTextButton a = new HTextButton("A", 0, 0, 100, 40);
            HGraphicButton b = new HGraphicButton(null, 0, 50, 100, 40);
            HStaticText t = new HStaticText("t", 0, 100, 100, 20);
            scene.add(a);
            scene.add(b);
            scene.add(t);
            a.addHFocusListener(new FocusRep("a"));
            b.addHFocusListener(new FocusRep("b"));
            scene.setVisible(true);
            print("traversable a=" + a.isFocusTraversable() + " b=" + b.isFocusTraversable()
                + " t=" + t.isFocusTraversable());
            print("nofocus=" + (scene.getFocusOwner() == null));
            a.requestFocus();
            settle();
            print("states " + state(a) + " " + state(b) + " " + state(t));
            b.requestFocus();
            settle();
            print("states " + state(a) + " " + state(b) + " " + state(t));
            print("owner=" + (scene.getFocusOwner() == b) + " " + b.isSelected() + " " + a.isSelected());
            a.setMove(KeyEvent.VK_DOWN, b);
            print("move=" + (a.getMove(KeyEvent.VK_DOWN) == b) + " " + (a.getMove(KeyEvent.VK_UP) == null));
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

    private static String state(HVisible v) { return Integer.toHexString(v.getInteractionState()); }
}
