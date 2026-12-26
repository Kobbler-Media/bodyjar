package awt;

import java.awt.*;
import java.awt.event.*;
import java.lang.reflect.InvocationTargetException;
import java.util.*;
import java.util.EmptyStackException;
import javax.tv.xlet.*;
import org.havi.ui.*;

/** Event queues, listeners of the toolkit and focus managers on a real event thread. */
public class QueueXlet implements Xlet {
    static HScene scene;

    static class Named extends Component {
        Named(String name, int x) {
            setName(name);
            setBounds(x, 0, 10, 10);
        }

        public boolean isFocusable() { return true; }

        protected void processKeyEvent(KeyEvent e) {
            if (e.getID() == KeyEvent.KEY_PRESSED) log("key " + getName() + " " + e.getKeyCode());
            super.processKeyEvent(e);
        }
    }

    static class Logged extends EventQueue {
        protected void dispatchEvent(AWTEvent e) {
            if (e.getID() == AWTEvent.RESERVED_ID_MAX + 1) log("first " + (getCurrentEvent() == e));
            super.dispatchEvent(e);
        }

        void end() {
            pop();
            try {
                pop();
            } catch (EmptyStackException e) {
                log("last queue stays");
            }
        }
    }

    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() throws XletStateChangeException {
        scene = HSceneFactory.getInstance().getDefaultHScene();
        try {
            if (Mode.next.equals("queue")) queue();
            else focus();
            if (Mode.next.equals("own manager")) replace();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private static AWTEvent custom(final int id) {
        return new AWTEvent(new Component() {
            protected void processEvent(AWTEvent e) { log("processed " + e.getID()); }
        }, id) {};
    }

    private static void drain() throws Exception {
        EventQueue.invokeAndWait(new Runnable() { public void run() {} });
    }

    private void queue() throws Exception {
        final EventQueue system = Toolkit.getDefaultToolkit().getSystemEventQueue();
        log("same " + (system == Toolkit.getDefaultToolkit().getSystemEventQueue()) + (EventQueue.getCurrentEvent() == null));
        Logged top = new Logged();
        system.push(top);
        system.postEvent(custom(AWTEvent.RESERVED_ID_MAX + 1));
        drain();
        top.end();
        system.postEvent(custom(AWTEvent.RESERVED_ID_MAX + 2));
        drain();
        EventQueue.invokeAndWait(new Runnable() {
            public void run() {
                system.postEvent(custom(AWTEvent.RESERVED_ID_MAX + 3));
                system.postEvent(custom(AWTEvent.RESERVED_ID_MAX + 4));
                log("peek " + (system.peekEvent().getID() - AWTEvent.RESERVED_ID_MAX)
                    + (system.peekEvent(AWTEvent.RESERVED_ID_MAX + 4) != null) + (system.peekEvent(5) == null));
                try {
                    log("next " + (system.getNextEvent().getID() - AWTEvent.RESERVED_ID_MAX));
                } catch (InterruptedException e) {
                    log("failed " + e);
                }
                try {
                    EventQueue.invokeAndWait(this);
                } catch (Error e) {
                    log("refused");
                } catch (Exception e) {
                    log("failed " + e);
                }
            }
        });
        drain();
        try {
            EventQueue.invokeAndWait(new Runnable() { public void run() { throw new IllegalStateException("x"); } });
        } catch (InvocationTargetException e) {
            log("wrapped " + e.getTargetException());
        }
        AWTEventListener l = new AWTEventListener() {
            public void eventDispatched(AWTEvent e) { log("seen " + e.getID()); }
        };
        Toolkit.getDefaultToolkit().addAWTEventListener(l, AWTEvent.KEY_EVENT_MASK);
        Component target = new Named("target", 0);
        scene.add(target);
        system.postEvent(new KeyEvent(target, KeyEvent.KEY_PRESSED, 0, 0, KeyEvent.VK_F1));
        system.postEvent(new FocusEvent(target, FocusEvent.FOCUS_GAINED));
        drain();
        Toolkit.getDefaultToolkit().removeAWTEventListener(l);
        system.postEvent(new KeyEvent(target, KeyEvent.KEY_PRESSED, 0, 0, KeyEvent.VK_F2));
        drain();
    }

    private void focus() throws Exception {
        FocusListener f = new FocusListener() {
            public void focusGained(FocusEvent e) {
                Component other = e.getOppositeComponent();
                log("gained " + e.getComponent().getName() + " from " + (other == null ? null : other.getName()));
            }

            public void focusLost(FocusEvent e) {}
        };
        for (int i = 0; i < 3; i++) {
            Component c = new Named("c" + i, i * 20);
            c.addFocusListener(f);
            scene.add(c);
        }
        scene.setVisible(true);
        scene.getComponent(0).requestFocus();
    }

    private static KeyboardFocusManager manager() {
        return KeyboardFocusManager.getCurrentKeyboardFocusManager();
    }

    public static void owner() {
        Component owner = manager().getFocusOwner();
        log("owner " + (owner == null ? null : owner.getName()));
    }

    public static void next() { manager().focusNextComponent(); }
    public static void previous() { manager().focusPreviousComponent(); }
    public static void clear() { manager().clearGlobalFocusOwner(); }

    public static void tab() throws Exception {
        press(KeyEvent.VK_TAB, 0);
    }

    public static void shiftTab() throws Exception {
        press(KeyEvent.VK_TAB, InputEvent.SHIFT_MASK);
    }

    private static void press(int code, int modifiers) throws Exception {
        Toolkit.getDefaultToolkit().getSystemEventQueue().postEvent(
            new KeyEvent(manager().getFocusOwner(), KeyEvent.KEY_PRESSED, 0, modifiers, code));
    }

    /** Swallows the red key and sends green to the first component. */
    private static void replace() {
        KeyboardFocusManager.setCurrentKeyboardFocusManager(new DefaultKeyboardFocusManager() {
            public boolean dispatchKeyEvent(KeyEvent e) {
                if (e.getKeyCode() == 403) return true;
                if (e.getKeyCode() == 404) {
                    redispatchEvent(scene.getComponent(0), e);
                    return true;
                }
                return super.dispatchKeyEvent(e);
            }
        });
    }
}
