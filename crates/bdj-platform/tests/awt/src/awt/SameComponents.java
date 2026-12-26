package awt;

import java.awt.*;
import java.awt.event.*;
import java.util.*;

/** Prints how component trees behave off the screen; jdk/SameComponents.txt holds a real JDK's output. */
public class SameComponents {
    public static void main(String[] args) {
        run();
    }

    private static void log(String s) {
        System.out.println(s);
    }

    private static class Item extends Component {
        Item(String name) { setName(name); }
        public String toString() { return getName(); }
        String params() { return paramString(); }
    }

    private static class Box extends Container {
        Box(String name) { setName(name); }
        public String toString() { return getName(); }
        String params() { return paramString(); }
        void validateNow() {
            synchronized (getTreeLock()) {
                validateTree();
            }
        }

        protected void addImpl(Component c, Object constraints, int index) {
            log("addImpl " + c + " " + constraints + " " + index);
            super.addImpl(c, constraints, index);
        }

        public void remove(int index) {
            log("remove " + index);
            super.remove(index);
        }
    }

    private static class Watch implements ContainerListener, HierarchyListener, HierarchyBoundsListener {
        public void componentAdded(ContainerEvent e) { log("added " + e.getChild() + " to " + e.getContainer()); }
        public void componentRemoved(ContainerEvent e) { log("removed " + e.getChild() + " from " + e.getContainer()); }

        public void hierarchyChanged(HierarchyEvent e) {
            log(e.getComponent() + " changed " + e.getChanged() + " in " + e.getChangedParent() + " " + e.getChangeFlags());
        }

        public void ancestorMoved(HierarchyEvent e) { log(e.getComponent() + ": " + e.getChanged() + " moved"); }
        public void ancestorResized(HierarchyEvent e) { log(e.getComponent() + ": " + e.getChanged() + " resized"); }
    }

    public static void run() {
        trees();
        refusals();
        sizes();
        oldNames();
        inherited();
        listeners();
        focusSettings();
        System.out.flush();
    }

    private static String children(Container c) {
        return Arrays.asList(c.getComponents()).toString();
    }

    private static void trees() {
        Watch watch = new Watch();
        Box a = new Box("a"), b = new Box("b");
        Item x = new Item("x"), y = new Item("y"), z = new Item("z");
        a.addContainerListener(watch);
        b.addContainerListener(watch);
        x.addHierarchyListener(watch);
        x.addHierarchyBoundsListener(watch);
        a.add(x);
        a.add(y, 0);
        a.add("text", z);
        a.add(b, new Integer(5), 1);
        log(children(a) + a.getComponentZOrder(x) + a.getComponentZOrder(new Item("other")) + a.countComponents());
        b.add(x);
        log(children(a) + children(b) + (x.getParent() == b));
        a.setSize(40, 30);
        a.setLocation(3, 4);
        a.setVisible(false);
        a.setComponentZOrder(z, 0);
        log(children(a));
        x.setBounds(0, 0, 5, 5);
        y.setBounds(2, 2, 10, 10);
        b.setBounds(5, 5, 20, 20);
        log("" + a.findComponentAt(6, 6));
        a.setVisible(true);
        log("" + a.findComponentAt(6, 6) + a.findComponentAt(new Point(3, 3)) + a.findComponentAt(12, 12)
            + a.findComponentAt(100, 1) + a.getComponentAt(6, 6) + a.locate(30, 1));
        a.remove(new Item("other"));
        a.remove(y);
        a.removeAll();
        log(children(a) + x.getParent());
        b.remove(x);
        b.remove(x);
        a.list();
    }

    private static void refusals() {
        final Box a = new Box("a"), b = new Box("b");
        a.add(b);
        a.setLayout(new BorderLayout());
        Runnable[] all = {
            new Runnable() { public void run() { a.add(new Item("i"), 7); } },
            new Runnable() { public void run() { a.add(new Item("i"), null, -2); } },
            new Runnable() { public void run() { b.add(a); } },
            new Runnable() { public void run() { a.add(a); } },
            new Runnable() { public void run() { a.add((Component) null); } },
            new Runnable() { public void run() { a.add(new Item("i"), "Nowhere"); } },
            new Runnable() { public void run() { a.remove(9); } },
            new Runnable() { public void run() { a.getComponent(9); } },
            new Runnable() { public void run() { a.setFocusTraversalKeys(9, null); } },
            new Runnable() { public void run() { b.getLocationOnScreen(); } },
        };
        for (int i = 0; i < all.length; i++) {
            try {
                all[i].run();
                log(i + " passed");
            } catch (NullPointerException e) {
                log(i + " null");
            } catch (ArrayIndexOutOfBoundsException e) {
                log(i + " bounds");
            } catch (RuntimeException e) {
                log(i + " " + e);
            }
        }
    }

    private static String size(Dimension d) {
        return d.width + "x" + d.height;
    }

    private static String sizes(Component c) {
        return size(c.getPreferredSize()) + " " + size(c.getMinimumSize()) + " " + size(c.getMaximumSize()) + " "
            + c.isPreferredSizeSet() + c.isMinimumSizeSet() + c.isMaximumSizeSet();
    }

    private static void sizes() {
        Item i = new Item("i");
        i.setSize(12, 13);
        Box flow = new Box("flow");
        flow.setLayout(new FlowLayout());
        flow.add(i);
        log(sizes(i) + " " + sizes(flow) + " " + sizes(new Box("none")));
        i.setPreferredSize(new Dimension(1, 2));
        i.setMinimumSize(new Dimension(3, 4));
        i.setMaximumSize(new Dimension(5, 6));
        flow.setMaximumSize(new Dimension(7, 8));
        i.getPreferredSize().width = 99;
        log(sizes(i) + " " + sizes(flow) + " " + flow.getAlignmentX() + i.getAlignmentY());
        i.setPreferredSize(null);
        log(sizes(i));
        flow.setBounds(1, 2, 30, 40);
        log(flow.params() + "|" + i.params());
        flow.validateNow();
        log("" + flow.isValid() + i.getBounds());
    }

    private static void oldNames() {
        Item i = new Item("i");
        i.move(1, 2);
        i.resize(3, 4);
        log(i.bounds() + " " + i.location() + i.size() + i.preferredSize() + i.minimumSize());
        i.reshape(5, 6, 7, 8);
        i.resize(new Dimension(9, 10));
        log(i.bounds() + " " + i.inside(8, 9) + i.inside(9, 9) + i.locate(1, 1) + i.getLocation(null));
        i.disable();
        i.hide();
        log(i.params());
        i.enable();
        i.show(true);
        i.layout();
        log(i.params() + i.isEnabled() + i.isVisible());
        i.show(false);
        i.enable(false);
        log(i.params());
    }

    private static void inherited() {
        Box a = new Box("a");
        Item i = new Item("i");
        a.add(i);
        log("" + i.getForeground() + i.getBackground() + i.isFontSet() + i.isForegroundSet());
        a.setForeground(Color.red);
        a.setBackground(Color.blue);
        a.setFont(new Font("Dialog", Font.BOLD, 9));
        a.setLocale(Locale.GERMANY);
        log("" + i.getForeground() + i.getBackground() + i.getFont().getSize() + i.isFontSet() + i.isForegroundSet()
            + i.isBackgroundSet() + a.isBackgroundSet() + a.isFontSet() + i.isCursorSet() + i.getLocale() + i.getIgnoreRepaint());
        i.setIgnoreRepaint(true);
        a.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
        log("" + i.getCursor() + i.getIgnoreRepaint() + a.isCursorSet() + new Cursor(Cursor.MOVE_CURSOR).getName()
            + Cursor.getDefaultCursor());
    }

    private static void listeners() {
        Item i = new Item("i");
        KeyAdapter keys = new KeyAdapter() {};
        MouseAdapter mouse = new MouseAdapter() {};
        i.addKeyListener(keys);
        i.addKeyListener(null);
        i.addMouseListener(mouse);
        i.addMouseListener(mouse);
        i.addMouseWheelListener(mouse);
        i.addMouseMotionListener(mouse);
        log("" + i.getKeyListeners().length + i.getMouseListeners().length + i.getMouseWheelListeners().length
            + i.getMouseMotionListeners().length + i.getFocusListeners().length + i.getComponentListeners().length
            + i.getHierarchyListeners().length + i.getHierarchyBoundsListeners().length
            + i.getListeners(MouseListener.class).length + i.getListeners(ActionListener.class).length
            + (i.getKeyListeners()[0] == keys) + new Box("b").getContainerListeners().length);
        i.removeMouseListener(mouse);
        i.removeKeyListener(keys);
        i.removeKeyListener(null);
        log("" + i.getKeyListeners().length + i.getMouseListeners().length);
    }

    private static void focusSettings() {
        Box a = new Box("a");
        Item i = new Item("i");
        a.add(i);
        log("" + a.isFocusCycleRoot() + i.isFocusCycleRoot(a) + i.getFocusCycleRootAncestor() + i.isFocusable()
            + i.getFocusTraversalKeysEnabled() + i.areFocusTraversalKeysSet(0) + i.getFocusTraversalKeys(0).size());
        a.setFocusCycleRoot(true);
        Set keys = new HashSet();
        keys.add(AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_F1, 0));
        a.setFocusTraversalKeys(KeyboardFocusManager.FORWARD_TRAVERSAL_KEYS, keys);
        log("" + a.isFocusCycleRoot() + a.isFocusCycleRoot(a) + i.isFocusCycleRoot(a) + i.getFocusCycleRootAncestor()
            + i.getFocusTraversalKeys(0) + i.areFocusTraversalKeysSet(0) + a.areFocusTraversalKeysSet(0));
        try {
            a.setFocusTraversalKeys(KeyboardFocusManager.BACKWARD_TRAVERSAL_KEYS, keys);
        } catch (IllegalArgumentException e) {
            log("taken");
        }
        log("" + AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_TAB, InputEvent.CTRL_MASK | InputEvent.SHIFT_MASK)
            + AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_F2, 0, true) + AWTKeyStroke.getAWTKeyStroke('a')
            + (AWTKeyStroke.getAWTKeyStroke('x').equals(AWTKeyStroke.getAWTKeyStroke(new Character('x'), 0))));
    }
}
