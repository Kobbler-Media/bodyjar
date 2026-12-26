package input;

import java.awt.Color;
import java.awt.Font;
import java.awt.event.*;
import javax.tv.util.*;
import javax.tv.xlet.*;
import org.davic.resources.ResourceClient;
import org.davic.resources.ResourceProxy;
import org.dvb.application.AppID;
import org.dvb.event.*;
import org.havi.ui.*;
import org.havi.ui.event.*;

/** Three buttons and user-event registrations; the first argument picks the combination. */
public class InputXlet implements Xlet, UserEventListener, ResourceClient {
    static final int VK_RIGHT = 39;
    static final int KEY_TYPED = 400;
    static final int VK_1 = 49;
    static final Font FONT = new Font("Dialog", Font.PLAIN, 24);
    private XletContext ctx;
    private String tag = "?";
    private String mode = "none";
    public static void print(String s) {
        System.out.println(s);
    }
    public static boolean deliverN(int type, int code) {
        return EventManager.getInstance().receiveKeyEventN(type, 0, code);
    }
    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        AppID id = (AppID) context.getXletProperty("org.dvb.application.appid");
        tag = String.valueOf(id.getAID());
    }
    public void startXlet() throws XletStateChangeException {
        String[] args = (String[]) ctx.getXletProperty(XletContext.ARGS);
        if (args != null && args.length > 0) {
            mode = args[0];
        }
        if (mode.startsWith("ui") || mode.equals("acc") || mode.equals("fault")) {
            buildScene();
        }
        if (mode.equals("acc")) {
            scheduleAccTimer();
        }
        EventManager em = EventManager.getInstance();
        if ("uiAwt".equals(mode) || "awt".equals(mode)) {
            UserEventRepository repo = new UserEventRepository("repo-" + tag);
            repo.addKey(VK_RIGHT);
            boolean ok = em.addExclusiveAccessToAWTEvent(this, repo);
            em.addUserEventListener(this, repo);
            print("registered:" + mode + ":" + tag + ":" + ok);
        } else if ("uiUe".equals(mode)) {
            UserEventRepository repo = new UserEventRepository("repo-" + tag);
            repo.addKey(VK_RIGHT);
            boolean ok = em.addUserEventListener(this, this, repo);
            print("registered:" + mode + ":" + tag + ":" + ok);
        } else if ("map".equals(mode)) {
            int[] vks = {
                48, 49, 50, 51, 52, 53, 54, 55, 56, 57, // VK_0..VK_9
                461, // HRcEvent.VK_POPUP_MENU
                38, 40, 37, 39, // UP, DOWN, LEFT, RIGHT
                10, // VK_ENTER
                403, 404, 405, 406, // HRcEvent.VK_COLORED_KEY_0..3
            };
            UserEventRepository repo = new UserEventRepository("repo-" + tag);
            for (int vk : vks) {
                repo.addKey(vk);
                repo.addUserEvent(new UserEvent(repo, UserEvent.UEF_KEY_EVENT,
                        KEY_TYPED, vk, 0, System.currentTimeMillis()));
            }
            em.addUserEventListener(this, repo);
            print("registered:map:" + tag);
        } else if ("fault".equals(mode)) {
            UserEventRepository repo = new UserEventRepository("repo-" + tag);
            repo.addKey(VK_1);
            em.addUserEventListener(this, repo);
            print("registered:fault:" + tag);
        }
        print("ready:" + mode + ":" + tag);
    }
    public void pauseXlet() {
    }
    public void destroyXlet(boolean force) throws XletStateChangeException {
        print("destroy:" + tag);
    }

    private void buildScene() {
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        HTextButton[] buttons = {button("PLAY", 150), button("STOP", 250), button("EXIT", 350)};
        link(buttons);
        buttons[0].addHActionListener(new Act());
        for (int i = 0; i < buttons.length; i++) {
            scene.add(buttons[i]);
            buttons[i].addKeyListener(new KeyRep(buttons[i].getActionCommand(), mode.equals("fault")));
        }
        buttons[0].requestFocus();
        scene.setVisible(true);
    }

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

    private void scheduleAccTimer() {
        TVTimer t = TVTimer.getTimer();
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(250);
        spec.addTVTimerWentOffListener(new TRep());
        t.scheduleTimerSpec(spec);
        print("timer:scheduled:" + tag);
    }

    public void userEventReceived(UserEvent e) {
        print("ue:" + tag + ":" + e.getType() + ":" + e.getCode());
    }

    public boolean requestRelease(ResourceProxy proxy, Object clientData) { return true; }
    public void release(ResourceProxy proxy) {}
    public void notifyRelease(ResourceProxy proxy) {}

    static class Rep implements HFocusListener {
        private final String label;

        Rep(String label) { this.label = label; }

        public void focusLost(FocusEvent e) { print("focus:lost:" + label); }
        public void focusGained(FocusEvent e) { print("focus:gained:" + label); }
    }

    static class Act implements HActionListener {
        public void actionPerformed(ActionEvent e) { print("action:" + e.getActionCommand()); }
    }

    static class KeyRep implements HKeyListener {
        private final String label;
        private final boolean fault;

        KeyRep(String label, boolean fault) {
            this.label = label;
            this.fault = fault;
        }

        public void keyPressed(KeyEvent e) {
            print("key:" + label + ":" + e.getKeyCode());
            if (fault) throw new RuntimeException("from " + label);
        }

        public void keyReleased(KeyEvent e) { print("released:" + label + ":" + e.getKeyCode()); }
        public void keyTyped(KeyEvent e) { print("typed:" + label + ":" + e.getKeyChar()); }
    }

    static class TRep implements TVTimerWentOffListener {
        public void timerWentOff(TVTimerWentOffEvent e) { print("timer:fire"); }
    }
}
