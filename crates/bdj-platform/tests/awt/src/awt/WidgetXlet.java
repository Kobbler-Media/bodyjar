package awt;

import java.awt.*;
import java.awt.event.*;
import javax.tv.xlet.*;
import org.havi.ui.*;
import org.havi.ui.event.*;

/** Interactive HAVi widgets that report what they hear. */
public class WidgetXlet implements Xlet {
    static HScene scene;
    static HComponent first;
    static HStaticAnimation animation;

    static class Ear implements HFocusListener, HActionListener, HTextListener, HItemListener,
            HAdjustmentListener, KeyListener {
        public void focusGained(FocusEvent e) { log("gained " + who(e) + " " + (e instanceof HFocusEvent)); }
        public void focusLost(FocusEvent e) { log("lost " + who(e)); }

        public void actionPerformed(ActionEvent e) {
            HVisible v = (HVisible) e.getSource();
            log("action " + who(e) + " " + e.getActionCommand() + " "
                + Integer.toHexString(v.getInteractionState()) + " " + (e instanceof HActionEvent));
        }

        public void textChanged(HTextEvent e) { text("text", e); }
        public void caretMoved(HTextEvent e) { text("caret", e); }

        private void text(String what, HTextEvent e) {
            HSinglelineEntry s = (HSinglelineEntry) e.getSource();
            log(what + " " + e.getID() + " [" + s.getTextContent(HState.NORMAL_STATE) + "] "
                + s.getCaretCharPosition() + " " + s.getEditMode());
        }

        public void selectionChanged(HItemEvent e) { item("selection", e); }
        public void currentItemChanged(HItemEvent e) { item("current", e); }

        private void item(String what, HItemEvent e) {
            HListGroup l = (HListGroup) e.getSource();
            HListElement i = (HListElement) e.getItem();
            log(what + " " + e.getID() + " " + (i == null ? "-" : i.getLabel()) + " " + l.getCurrentIndex()
                + " " + l.getNumSelected() + " " + l.getSelectionMode());
        }

        public void valueChanged(HAdjustmentEvent e) {
            HRangeValue r = (HRangeValue) e.getSource();
            log("value " + e.getID() + " " + r.getValue() + " " + r.getAdjustMode());
        }

        public void keyPressed(KeyEvent e) { log("key " + who(e) + " " + e.getKeyCode()); }
        public void keyTyped(KeyEvent e) {}
        public void keyReleased(KeyEvent e) {}
    }

    static final Ear EAR = new Ear();

    static String who(java.util.EventObject e) { return ((Component) e.getSource()).getName(); }

    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        String mode = Mode.next;
        scene = HSceneFactory.getInstance().getDefaultHScene();
        try {
            if (mode.equals("buttons")) buttons();
            else if (mode.equals("toggles")) toggles();
            else if (mode.equals("entry")) entry();
            else if (mode.equals("list")) list();
            else if (mode.equals("range")) range();
            else if (mode.equals("animation")) animation();
            else if (mode.equals("broken animation")) {
                brokenAnimation();
                animation();
            }
            else if (mode.equals("events")) events();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private static void place(String name, HComponent c, int x) {
        c.setName(name);
        c.setBounds(x, 10, 40, 40);
        if (c instanceof HNavigable) ((HNavigable) c).addHFocusListener(EAR);
        c.addKeyListener(EAR);
        scene.add(c);
    }

    private static void open(HComponent focus) {
        first = focus;
        focus.requestFocus();
        scene.setVisible(true);
    }

    private void buttons() {
        HGraphicButton a = new HGraphicButton(LookXlet.square(36, Color.red), LookXlet.square(36, Color.green),
            LookXlet.square(36, Color.blue));
        a.setActionCommand("go");
        a.addHActionListener(EAR);
        HTextButton b = new HTextButton("b") {
            public void processHActionEvent(HActionEvent e) {
                log("overridden " + e.getID());
                super.processHActionEvent(e);
            }
        };
        HText c = new HText("c");
        a.setForeground(Color.white);
        place("a", a, 10);
        place("b", b, 60);
        place("c", c, 110);
        a.setFocusTraversal(null, null, null, b);
        b.setFocusTraversal(null, null, a, c);
        c.setMove(KeyEvent.VK_LEFT, b);
        c.setMove(HRcEvent.VK_COLORED_KEY_0, a);
        log("moves " + LookXlet.join(b.getNavigationKeys()) + " " + (b.getMove(KeyEvent.VK_LEFT) == a) + " "
            + (a.getMove(KeyEvent.VK_LEFT) == null));
        open(a);
    }

    public static void disable() { first.setEnabled(false); }

    public static void report() {
        log("state " + Integer.toHexString(((HVisible) first).getInteractionState()) + " "
            + ((HNavigable) first).isSelected());
    }

    private void toggles() {
        HToggleGroup group = new HToggleGroup();
        HToggleButton[] t = new HToggleButton[3];
        for (int i = 0; i < 3; i++) {
            t[i] = new HToggleButton(LookXlet.square(4, Color.red), i == 0, group) {
                public void setSwitchableState(boolean on) {
                    super.setSwitchableState(on);
                    log(getName() + " " + getSwitchableState());
                }
            };
            t[i].addHActionListener(EAR);
            place("t" + i, t[i], 10 + 50 * i);
        }
        t[0].setMove(KeyEvent.VK_RIGHT, t[1]);
        group.setForcedSelection(true);
        first = t[0];
        toggled = t;
        open(t[0]);
    }

    static HToggleButton[] toggled;

    public static void showToggles() {
        StringBuffer b = new StringBuffer("toggles");
        for (int i = 0; i < 3; i++) b.append(" ").append(toggled[i].getSwitchableState());
        log(b + " " + toggled[0].getToggleGroup().getCurrent().getName());
    }

    private void entry() {
        HSinglelineEntry e = new HSinglelineEntry("5", 0, 0, 40, 40, 3, null, Color.white);
        e.setType(HKeyboardInputPreferred.INPUT_NUMERIC);
        e.addHTextListener(EAR);
        place("e", e, 10);
        HText next = new HText("next");
        place("next", next, 60);
        e.setMove(KeyEvent.VK_LEFT, next);
        log("inserted " + e.insertChar('x') + " " + e.deletePreviousChar() + " " + e.deleteNextChar());
        open(e);
    }

    private void list() {
        HListGroup l = new HListGroup();
        l.addItem(new HListElement("one"), HListGroup.ADD_INDEX_END);
        l.addItem(new HListElement("three"), HListGroup.ADD_INDEX_END);
        l.addItem(new HListElement("two"), 1);
        l.addItemListener(EAR);
        HText next = new HText("next");
        place("l", l, 10);
        place("next", next, 60);
        l.setMove(KeyEvent.VK_RIGHT, next);
        l.setMove(KeyEvent.VK_DOWN, next);
        first = l;
        open(l);
    }

    public static void program() {
        HListGroup l = (HListGroup) first;
        l.setMultiSelection(true);
        l.setCurrentItem(2);
        l.setItemSelected(1, true);
        log("indices " + LookXlet.join(l.getSelectionIndices()) + " same " + l.setCurrentItem(2) + " bad "
            + l.setCurrentItem(9));
        HListElement gone = l.removeItem(0);
        log("removed " + gone.getLabel() + " " + l.getCurrentIndex() + " " + l.getCurrentItem().getLabel() + " "
            + l.getNumSelected());
        l.clearSelection();
        l.removeAllItems();
        log("empty " + l.getCurrentIndex() + " " + l.getNumItems() + " " + (l.getCurrentItem() == null) + " "
            + (l.getSelection() == null));
        try {
            l.getItem(0);
        } catch (IllegalArgumentException e) {
            log("no item 0");
        }
    }

    private void range() {
        HRangeValue r = new HRangeValue(HOrientable.ORIENT_BOTTOM_TO_TOP, 0, 10, 3);
        r.setUnitIncrement(2);
        r.setBlockIncrement(5);
        r.addAdjustmentListener(EAR);
        place("r", r, 10);
        log("range " + r.setRange(5, 5) + " " + r.setRange(0, 9) + " " + r.getMaxValue());
        open(r);
    }

    private void animation() {
        Image[] frames = {LookXlet.square(36, Color.red), LookXlet.square(36, Color.green),
            LookXlet.square(36, Color.blue)};
        animation = new HStaticAnimation(frames, 1, HAnimateEffect.PLAY_ALTERNATING, 2);
        HAnimateLook look = new HAnimateLook() {
            public void widgetChanged(HVisible v, HChangeData[] changes) {
                super.widgetChanged(v, changes);
                if (changes[0].hint == HVisible.ANIMATION_POSITION_CHANGE)
                    log("frame " + ((HStaticAnimation) v).getPosition() + " after " + changes[0].data);
            }
        };
        try {
            animation.setLook(look);
        } catch (Exception e) {
            log("failed " + e);
        }
        place("film", animation, 10);
        scene.setVisible(true);
        animation.start();
    }

    /** Its look throws whenever the timer shows another frame. */
    private void brokenAnimation() throws HInvalidLookException {
        Image[] frames = {LookXlet.square(36, Color.red), LookXlet.square(36, Color.green)};
        HStaticAnimation broken = new HStaticAnimation(frames, 1, HAnimateEffect.PLAY_REPEATING, 4);
        broken.setLook(new HAnimateLook() {
            public void widgetChanged(HVisible v, HChangeData[] changes) {
                if (changes[0].hint == HVisible.ANIMATION_POSITION_CHANGE) {
                    log("broken");
                    throw new IllegalStateException("broken look");
                }
            }
        });
        place("broken", broken, 60);
        broken.start();
    }

    public static void reportAnimation() {
        log("animated " + animation.isAnimated() + " " + animation.getPosition());
    }

    public static void showAnimation() {
        animation.setPosition(2);
        animation.setPlayMode(HAnimateEffect.PLAY_REPEATING);
        animation.setRepeatCount(HAnimateEffect.REPEAT_INFINITE);
    }

    private static class Loud extends HComponent implements HActionInputPreferred, HNavigationInputPreferred,
            HAdjustmentInputPreferred, HSelectionInputPreferred, HKeyboardInputPreferred {
        public void processHActionEvent(HActionEvent e) { log("process action " + e.getID()); }
        public String getActionCommand() { return null; }
        public int[] getNavigationKeys() { return null; }
        public void processHFocusEvent(HFocusEvent e) {
            log("process focus " + e.getID() + " " + e.getTransferId());
        }
        public boolean getAdjustMode() { return false; }
        public void setAdjustMode(boolean on) {}
        public void processHAdjustmentEvent(HAdjustmentEvent e) { log("process adjust " + e.getID()); }
        public int getOrientation() { return 0; }
        public void setOrientation(int o) {}
        public boolean getSelectionMode() { return false; }
        public void setSelectionMode(boolean on) {}
        public void processHItemEvent(HItemEvent e) { log("process item " + e.getID()); }
        public boolean getEditMode() { return false; }
        public void setEditMode(boolean on) {}
        public int getType() { return INPUT_ANY; }
        public char[] getValidInput() { return null; }
        public void processHTextEvent(HTextEvent e) { log("process text " + e.getID()); }
        public void processHKeyEvent(HKeyEvent e) {}
    }

    private void events() {
        Loud l = new Loud();
        place("loud", l, 10);
        l.dispatchEvent(new HActionEvent(l, ActionEvent.ACTION_PERFORMED, "x"));
        l.dispatchEvent(new HAdjustmentEvent(l, HAdjustmentEvent.ADJUST_MORE));
        l.dispatchEvent(new HItemEvent(l, HItemEvent.ITEM_END_CHANGE, null));
        l.dispatchEvent(new HTextEvent(l, HTextEvent.CARET_PREV_PAGE));
        l.dispatchEvent(new HFocusEvent(l, HFocusEvent.FOCUS_TRANSFER, KeyEvent.VK_UP));
        l.dispatchEvent(new FocusEvent(l, FocusEvent.FOCUS_LOST));
        HKeyEvent k = new HKeyEvent(l, KeyEvent.KEY_PRESSED, 0, 0, HRcEvent.VK_COLORED_KEY_1);
        log("rc " + (k instanceof KeyEvent) + " " + k.getKeyCode() + " " + HRcCapabilities.isSupported(403));
        HEventGroup g = new HEventGroup();
        g.addAllArrowKeys();
        g.addKey(KeyEvent.VK_ENTER);
        log("group " + LookXlet.join(g.getKeyEvents()));
        HContainer c = new HContainer(1, 2, 3, 4);
        try {
            c.setMatte(new HFlatMatte(0.5f));
        } catch (Exception e) {
            log("failed " + e);
        }
        log("container matte " + (c.getMatte() != null));
        try {
            l.setMatte(new HFlatEffectMatte(new float[] {0f, 1f}));
            log("matte " + ((HFlatEffectMatte) l.getMatte()).getMatteData().length);
        } catch (Exception e) {
            log("failed " + e);
        }
    }
}
