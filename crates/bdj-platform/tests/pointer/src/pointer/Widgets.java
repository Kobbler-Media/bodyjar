package pointer;

import java.awt.*;
import java.awt.event.*;
import javax.tv.xlet.*;
import org.havi.ui.*;
import org.havi.ui.event.*;

/** HAVi buttons, one of them disabled, and components that hear the mouse. */
public class Widgets implements Xlet {
    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        if (Mode.next.equals("buttons")) buttons(scene); else listeners(scene);
        scene.setVisible(true);
        Mode.log("ready");
    }

    private void buttons(HScene scene) {
        for (int i = 0; i < 4; i++) {
            final int n = i;
            HTextButton b = new HTextButton("Button " + i, 200 + 400 * i, 500, 300, 100);
            b.addHActionListener(new HActionListener() {
                public void actionPerformed(ActionEvent e) { Mode.log("selected " + n); }
            });
            b.addHFocusListener(new HFocusListener() {
                public void focusGained(FocusEvent e) { Mode.log("focus " + n); }
                public void focusLost(FocusEvent e) {}
            });
            b.setEnabled(i != 2);
            scene.add(b);
            if (i == 0) b.requestFocus();
        }
    }

    private void listeners(HScene scene) {
        Container box = new Container();
        box.setBounds(100, 100, 800, 800);
        Component heard = new Component() {};
        heard.setBounds(50, 50, 200, 200);
        heard.addMouseListener(new MouseAdapter() {
            public void mousePressed(MouseEvent e) { report("pressed", e); }
            public void mouseReleased(MouseEvent e) { report("released", e); }
            public void mouseClicked(MouseEvent e) { report("clicked", e); }
            public void mouseEntered(MouseEvent e) { Mode.log("entered"); }
            public void mouseExited(MouseEvent e) { Mode.log("exited"); }
        });
        heard.addMouseMotionListener(new MouseMotionAdapter() {
            public void mouseDragged(MouseEvent e) { report("dragged", e); }
        });
        Component overriding = new Component() {
            protected void processMouseEvent(MouseEvent e) { report("overridden " + e.getID(), e); }
        };
        overriding.setBounds(400, 50, 200, 200);
        box.add(heard);
        box.add(overriding);
        scene.add(box);
    }

    private static void report(String what, MouseEvent e) {
        Mode.log(what + " " + e.getX() + "," + e.getY() + " " + e.getModifiers() + " " + e.getClickCount() + " "
            + e.getButton());
    }
}
