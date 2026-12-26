package java.awt;

import java.awt.event.KeyEvent;
import java.util.HashSet;
import java.util.Set;

/** Decides which component keys go to and which keys move the focus. Each application has its own. */
public abstract class KeyboardFocusManager {
    public static final int FORWARD_TRAVERSAL_KEYS = 0;
    public static final int BACKWARD_TRAVERSAL_KEYS = 1;
    public static final int UP_CYCLE_TRAVERSAL_KEYS = 2;
    public static final int DOWN_CYCLE_TRAVERSAL_KEYS = 3;

    private final Object[] defaultKeys = new Object[DOWN_CYCLE_TRAVERSAL_KEYS + 1];
    private Window focusedWindow;
    private Window activeWindow;
    private Container focusCycleRoot;

    public KeyboardFocusManager() {
        defaultKeys[FORWARD_TRAVERSAL_KEYS] = tab(0);
        defaultKeys[BACKWARD_TRAVERSAL_KEYS] = tab(java.awt.event.InputEvent.SHIFT_MASK);
        defaultKeys[UP_CYCLE_TRAVERSAL_KEYS] = new HashSet();
        defaultKeys[DOWN_CYCLE_TRAVERSAL_KEYS] = new HashSet();
    }

    private static Set tab(int modifiers) {
        Set keys = new HashSet();
        keys.add(AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_TAB, modifiers));
        keys.add(AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_TAB, modifiers | java.awt.event.InputEvent.CTRL_MASK));
        return keys;
    }

    public static KeyboardFocusManager getCurrentKeyboardFocusManager() {
        KeyboardFocusManager manager = Host.focusManager();
        if (manager == null) {
            manager = new DefaultKeyboardFocusManager();
            Host.setFocusManager(manager);
        }
        return manager;
    }

    /** Null brings the default manager back. */
    public static void setCurrentKeyboardFocusManager(KeyboardFocusManager manager) {
        Host.setFocusManager(manager);
    }

    public Component getFocusOwner() {
        return Host.focusOwner();
    }

    protected Component getGlobalFocusOwner() {
        return Host.focusOwner();
    }

    protected void setGlobalFocusOwner(Component owner) {
        if (owner == null) clearGlobalFocusOwner();
        else owner.requestFocus();
    }

    public Component getPermanentFocusOwner() {
        return Host.focusOwner();
    }

    protected Component getGlobalPermanentFocusOwner() {
        return Host.focusOwner();
    }

    protected void setGlobalPermanentFocusOwner(Component owner) {
        setGlobalFocusOwner(owner);
    }

    public void clearGlobalFocusOwner() {
        Host.dropFocus();
    }

    public Window getFocusedWindow() {
        return focusedWindow;
    }

    protected Window getGlobalFocusedWindow() {
        return focusedWindow;
    }

    protected void setGlobalFocusedWindow(Window window) {
        focusedWindow = window;
    }

    public Window getActiveWindow() {
        return activeWindow;
    }

    protected Window getGlobalActiveWindow() {
        return activeWindow;
    }

    protected void setGlobalActiveWindow(Window window) {
        activeWindow = window;
    }

    /** The cycle set last, or the one the focus is in. */
    public Container getCurrentFocusCycleRoot() {
        Component owner = getFocusOwner();
        return focusCycleRoot != null || owner == null ? focusCycleRoot : owner.getFocusCycleRootAncestor();
    }

    protected Container getGlobalCurrentFocusCycleRoot() {
        return getCurrentFocusCycleRoot();
    }

    public void setGlobalCurrentFocusCycleRoot(Container root) {
        focusCycleRoot = root;
    }

    public Set getDefaultFocusTraversalKeys(int id) {
        Traversal.check(id, DOWN_CYCLE_TRAVERSAL_KEYS);
        return (Set) defaultKeys[id];
    }

    public void setDefaultFocusTraversalKeys(int id, Set keys) {
        Traversal.check(id, DOWN_CYCLE_TRAVERSAL_KEYS);
        if (keys == null) throw new IllegalArgumentException("cannot set null Set of default focus traversal keys");
        defaultKeys[id] = Traversal.checked(keys, id, defaultKeys);
    }

    /** Hands an event to a component without asking this manager again. */
    public final void redispatchEvent(Component target, AWTEvent e) {
        target.processEvent(e);
    }

    public abstract boolean dispatchEvent(AWTEvent e);

    public abstract boolean dispatchKeyEvent(KeyEvent e);

    public abstract boolean postProcessKeyEvent(KeyEvent e);

    public abstract void processKeyEvent(Component focused, KeyEvent e);

    protected abstract void enqueueKeyEvents(long after, Component untilFocused);

    protected abstract void dequeueKeyEvents(long after, Component untilFocused);

    protected abstract void discardKeyEvents(Component comp);

    public abstract void focusNextComponent(Component c);

    public abstract void focusPreviousComponent(Component c);

    public abstract void upFocusCycle(Component c);

    public abstract void downFocusCycle(Container c);

    public final void focusNextComponent() {
        Component owner = getFocusOwner();
        if (owner != null) focusNextComponent(owner);
    }

    public final void focusPreviousComponent() {
        Component owner = getFocusOwner();
        if (owner != null) focusPreviousComponent(owner);
    }

    public final void upFocusCycle() {
        Component owner = getFocusOwner();
        if (owner != null) upFocusCycle(owner);
    }

    public final void downFocusCycle() {
        Component owner = getFocusOwner();
        if (owner instanceof Container) downFocusCycle((Container) owner);
    }
}
