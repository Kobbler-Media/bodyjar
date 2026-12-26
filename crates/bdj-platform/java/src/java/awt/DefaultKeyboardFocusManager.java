package java.awt;

import java.awt.event.KeyEvent;

/** Gives keys to the focused component unless they move the focus. */
public class DefaultKeyboardFocusManager extends KeyboardFocusManager {
    public DefaultKeyboardFocusManager() {}

    public boolean dispatchEvent(AWTEvent e) {
        return e instanceof KeyEvent && dispatchKeyEvent((KeyEvent) e);
    }

    public boolean dispatchKeyEvent(KeyEvent e) {
        Component target = e.getComponent();
        processKeyEvent(target, e);
        if (!e.isConsumed()) redispatchEvent(target, e);
        return postProcessKeyEvent(e);
    }

    public boolean postProcessKeyEvent(KeyEvent e) {
        return true;
    }

    public void processKeyEvent(Component focused, KeyEvent e) {
        if (e.isConsumed() || !focused.getFocusTraversalKeysEnabled()) return;
        AWTKeyStroke stroke = AWTKeyStroke.getAWTKeyStrokeForEvent(e);
        boolean root = focused instanceof Container && ((Container) focused).isFocusCycleRoot();
        for (int id = FORWARD_TRAVERSAL_KEYS; id <= (root ? DOWN_CYCLE_TRAVERSAL_KEYS : UP_CYCLE_TRAVERSAL_KEYS); id++) {
            if (!focused.getFocusTraversalKeys(id).contains(stroke)) continue;
            e.consume();
            if (id == FORWARD_TRAVERSAL_KEYS) focusNextComponent(focused);
            else if (id == BACKWARD_TRAVERSAL_KEYS) focusPreviousComponent(focused);
            else if (id == UP_CYCLE_TRAVERSAL_KEYS) upFocusCycle(focused);
            else downFocusCycle((Container) focused);
            return;
        }
    }

    /** The focus moves at once, so no key has to wait for it. */
    protected void enqueueKeyEvents(long after, Component untilFocused) {}

    protected void dequeueKeyEvents(long after, Component untilFocused) {}

    protected void discardKeyEvents(Component comp) {}

    public void focusNextComponent(Component c) {
        if (c != null) c.transferFocus();
    }

    public void focusPreviousComponent(Component c) {
        if (c != null) c.transferFocusBackward();
    }

    public void upFocusCycle(Component c) {
        if (c != null) c.transferFocusUpCycle();
    }

    public void downFocusCycle(Container c) {
        if (c != null) c.transferFocusDownCycle();
    }
}
