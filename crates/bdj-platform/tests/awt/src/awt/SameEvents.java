package awt;

import java.awt.*;
import java.awt.event.*;
import java.util.EventListener;

/** Prints what events and multicasters answer; jdk/SameEvents.txt holds a real JDK's output. */
public class SameEvents {
    public static void main(String[] args) {
        run();
    }

    private static void log(Object s) {
        System.out.println(s);
    }

    /** Keyboard and mouse handling without a screen. */
    private static class Box extends Container implements Adjustable, ItemSelectable {
        public String toString() { return "box"; }
        public int getOrientation() { return HORIZONTAL; }
        public void setMinimum(int v) {}
        public int getMinimum() { return 0; }
        public void setMaximum(int v) {}
        public int getMaximum() { return 9; }
        public void setUnitIncrement(int v) {}
        public int getUnitIncrement() { return 1; }
        public void setBlockIncrement(int v) {}
        public int getBlockIncrement() { return 3; }
        public void setVisibleAmount(int v) {}
        public int getVisibleAmount() { return 1; }
        public void setValue(int v) {}
        public int getValue() { return 5; }
        public void addAdjustmentListener(AdjustmentListener l) {}
        public void removeAdjustmentListener(AdjustmentListener l) {}
        public Object[] getSelectedObjects() { return null; }
        public void addItemListener(ItemListener l) {}
        public void removeItemListener(ItemListener l) {}
    }

    public static void run() {
        Box box = new Box();
        box.setName("box");
        box.setBounds(3, 4, 50, 60);
        log(new ActionEvent(box, 1001, "go", 77L, 3));
        log(new ActionEvent("other", 1002, null, 0L, 0));
        log(new ItemEvent(box, 701, "thing", ItemEvent.SELECTED));
        for (int id = 99; id < 104; id++) log(new ComponentEvent(box, id));
        log(new ContainerEvent(box, 300, box));
        log(new AdjustmentEvent(box, 601, AdjustmentEvent.TRACK, 9, true));
        log(new TextEvent(box, 900));
        log(new PaintEvent(box, 800, new Rectangle(1, 2, 3, 4)));
        log(new HierarchyEvent(box, 1400, box, box, 5));
        log(new HierarchyEvent(box, 1402, box, null));
        MouseWheelEvent wheel = new MouseWheelEvent(box, 507, 5, 0, 1, 2, 0, false, 0, 3, -2);
        log(wheel.getUnitsToScroll() + " " + wheel.getScrollAmount() + " " + wheel.getWheelRotation());
        MouseEvent mouse = new MouseEvent(box, 501, 5, 17, 1, 2, 30, 40, 2, true, 1);
        mouse.translatePoint(5, 5);
        log(mouse.getPoint() + " " + mouse.getLocationOnScreen() + mouse.getXOnScreen() + mouse.getYOnScreen());
        KeyEvent key = new KeyEvent(box, 401, 5, 0, KeyEvent.VK_LEFT, KeyEvent.CHAR_UNDEFINED, KeyEvent.KEY_LOCATION_NUMPAD);
        log(key.getKeyLocation() + " " + key.getSource().equals(box));
        key.setSource("elsewhere");
        log(key.getSource());
        modifiers(box);
        names();
        chains();
        invocation();
    }

    private static void modifiers(Component box) {
        int[] masks = {0, 1, 2, 4, 8, 32, 11, 64, 128, 256, 512, 8192, 576};
        for (int i = 0; i < masks.length; i++) {
            KeyEvent k = new KeyEvent(box, 401, 5, masks[i], 65, 'a');
            log(masks[i] + ": " + k.getModifiers() + " " + k.getModifiersEx() + " " + k.isShiftDown() + k.isControlDown()
                + k.isMetaDown() + k.isAltDown() + k.isAltGraphDown());
        }
        MouseEvent m = new MouseEvent(box, 506, 5, InputEvent.BUTTON1_DOWN_MASK | 64, 1, 2, 1, false, 0);
        log(m.getModifiers() + " " + m.getModifiersEx());
    }

    private static void names() {
        StringBuffer out = new StringBuffer();
        for (int code = 1; code < 600; code++) {
            String text = KeyEvent.getKeyText(code);
            if (!text.startsWith("Unknown")) out.append(text + "|");
        }
        log(out + KeyEvent.getKeyText(61451) + "|" + KeyEvent.getKeyText(999));
        for (int m = 1; m < 16384; m *= 2) {
            log(KeyEvent.getKeyModifiersText(m) + "|" + MouseEvent.getMouseModifiersText(m) + "|"
                + InputEvent.getModifiersExText(m));
        }
        log(KeyEvent.getKeyModifiersText(63) + "|" + InputEvent.getModifiersExText(16320));
    }

    private static class Named extends MouseAdapter implements ActionListener {
        private final String name;
        Named(String name) { this.name = name; }
        public void actionPerformed(ActionEvent e) { log(name + " " + e.getActionCommand()); }
        public void mouseMoved(MouseEvent e) { log(name + " moved"); }
    }

    private static class Chain extends AWTEventMulticaster {
        Chain(EventListener a, EventListener b) { super(a, b); }
        static EventListener without(EventListener l, EventListener old) { return removeInternal(l, old); }
    }

    private static void chains() {
        ActionListener a = new Named("a"), b = new Named("b"), c = new Named("c");
        ActionListener all = AWTEventMulticaster.add(AWTEventMulticaster.add(AWTEventMulticaster.add(null, a), b), c);
        ActionEvent go = new ActionEvent("x", 1001, "go");
        all.actionPerformed(go);
        ActionListener two = AWTEventMulticaster.remove(all, b);
        two.actionPerformed(go);
        log(AWTEventMulticaster.getListeners(all, ActionListener.class).length + " "
            + AWTEventMulticaster.getListeners(two, MouseListener.class).getClass().getName() + " "
            + AWTEventMulticaster.getListeners(null, KeyListener.class).length);
        log((AWTEventMulticaster.remove(two, b) == two) + " " + (AWTEventMulticaster.remove(two, a) == c) + " "
            + (AWTEventMulticaster.remove(a, a) == null) + " " + (Chain.without(a, b) == a));
        MouseMotionListener m = AWTEventMulticaster.add((MouseMotionListener) a, (MouseMotionListener) b);
        m.mouseMoved(null);
    }

    private static void invocation() {
        InvocationEvent e = new InvocationEvent("x", new Runnable() {
            public void run() {
                throw new IllegalStateException("inside");
            }
        }, new Object(), true);
        e.dispatch();
        log(e.getID() + " " + e.getException() + " " + (e.getThrowable() == e.getException()) + " " + (e.getWhen() > 0));
    }
}
