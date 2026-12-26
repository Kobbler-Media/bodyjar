package java.awt;

import java.awt.event.*;
import java.util.ArrayList;
import java.util.EventListener;

/** An immutable pair of listeners, either of which may be a pair, that receives every event for both. */
public class AWTEventMulticaster implements ActionListener, AdjustmentListener, ComponentListener, ContainerListener, FocusListener,
        HierarchyBoundsListener, HierarchyListener, ItemListener, KeyListener, MouseListener,
        MouseMotionListener, MouseWheelListener, TextListener, WindowFocusListener, WindowListener,
        WindowStateListener {
    protected final EventListener a;
    protected final EventListener b;

    protected AWTEventMulticaster(EventListener a, EventListener b) {
        this.a = a;
        this.b = b;
    }

    /** The pair without a listener; itself when the listener is not in it. */
    protected EventListener remove(EventListener old) {
        if (old == a) return b;
        if (old == b) return a;
        EventListener restA = removeInternal(a, old), restB = removeInternal(b, old);
        return restA == a && restB == b ? this : addInternal(restA, restB);
    }

    protected static EventListener addInternal(EventListener a, EventListener b) {
        if (a == null) return b;
        return b == null ? a : new AWTEventMulticaster(a, b);
    }

    protected static EventListener removeInternal(EventListener l, EventListener old) {
        if (l == old) return null;
        return l instanceof AWTEventMulticaster ? ((AWTEventMulticaster) l).remove(old) : l;
    }

    /** The listeners of a type under one, in the order they were added. */
    public static EventListener[] getListeners(EventListener l, Class type) {
        ArrayList found = new ArrayList();
        collect(l, type, found);
        return ListenerArrays.of(found.toArray(), type);
    }

    private static void collect(EventListener l, Class type, ArrayList found) {
        if (l instanceof AWTEventMulticaster) {
            collect(((AWTEventMulticaster) l).a, type, found);
            collect(((AWTEventMulticaster) l).b, type, found);
        } else if (type.isInstance(l)) {
            found.add(l);
        }
    }

    public static ActionListener add(ActionListener a, ActionListener b) {
        return (ActionListener) addInternal(a, b);
    }

    public static ActionListener remove(ActionListener l, ActionListener old) {
        return (ActionListener) removeInternal(l, old);
    }

    public void actionPerformed(ActionEvent e) {
        ((ActionListener) a).actionPerformed(e);
        ((ActionListener) b).actionPerformed(e);
    }

    public static AdjustmentListener add(AdjustmentListener a, AdjustmentListener b) {
        return (AdjustmentListener) addInternal(a, b);
    }

    public static AdjustmentListener remove(AdjustmentListener l, AdjustmentListener old) {
        return (AdjustmentListener) removeInternal(l, old);
    }

    public void adjustmentValueChanged(AdjustmentEvent e) {
        ((AdjustmentListener) a).adjustmentValueChanged(e);
        ((AdjustmentListener) b).adjustmentValueChanged(e);
    }

    public static ComponentListener add(ComponentListener a, ComponentListener b) {
        return (ComponentListener) addInternal(a, b);
    }

    public static ComponentListener remove(ComponentListener l, ComponentListener old) {
        return (ComponentListener) removeInternal(l, old);
    }

    public void componentResized(ComponentEvent e) {
        ((ComponentListener) a).componentResized(e);
        ((ComponentListener) b).componentResized(e);
    }

    public void componentMoved(ComponentEvent e) {
        ((ComponentListener) a).componentMoved(e);
        ((ComponentListener) b).componentMoved(e);
    }

    public void componentShown(ComponentEvent e) {
        ((ComponentListener) a).componentShown(e);
        ((ComponentListener) b).componentShown(e);
    }

    public void componentHidden(ComponentEvent e) {
        ((ComponentListener) a).componentHidden(e);
        ((ComponentListener) b).componentHidden(e);
    }

    public static ContainerListener add(ContainerListener a, ContainerListener b) {
        return (ContainerListener) addInternal(a, b);
    }

    public static ContainerListener remove(ContainerListener l, ContainerListener old) {
        return (ContainerListener) removeInternal(l, old);
    }

    public void componentAdded(ContainerEvent e) {
        ((ContainerListener) a).componentAdded(e);
        ((ContainerListener) b).componentAdded(e);
    }

    public void componentRemoved(ContainerEvent e) {
        ((ContainerListener) a).componentRemoved(e);
        ((ContainerListener) b).componentRemoved(e);
    }

    public static FocusListener add(FocusListener a, FocusListener b) {
        return (FocusListener) addInternal(a, b);
    }

    public static FocusListener remove(FocusListener l, FocusListener old) {
        return (FocusListener) removeInternal(l, old);
    }

    public void focusGained(FocusEvent e) {
        ((FocusListener) a).focusGained(e);
        ((FocusListener) b).focusGained(e);
    }

    public void focusLost(FocusEvent e) {
        ((FocusListener) a).focusLost(e);
        ((FocusListener) b).focusLost(e);
    }

    public static HierarchyBoundsListener add(HierarchyBoundsListener a, HierarchyBoundsListener b) {
        return (HierarchyBoundsListener) addInternal(a, b);
    }

    public static HierarchyBoundsListener remove(HierarchyBoundsListener l, HierarchyBoundsListener old) {
        return (HierarchyBoundsListener) removeInternal(l, old);
    }

    public void ancestorMoved(HierarchyEvent e) {
        ((HierarchyBoundsListener) a).ancestorMoved(e);
        ((HierarchyBoundsListener) b).ancestorMoved(e);
    }

    public void ancestorResized(HierarchyEvent e) {
        ((HierarchyBoundsListener) a).ancestorResized(e);
        ((HierarchyBoundsListener) b).ancestorResized(e);
    }

    public static HierarchyListener add(HierarchyListener a, HierarchyListener b) {
        return (HierarchyListener) addInternal(a, b);
    }

    public static HierarchyListener remove(HierarchyListener l, HierarchyListener old) {
        return (HierarchyListener) removeInternal(l, old);
    }

    public void hierarchyChanged(HierarchyEvent e) {
        ((HierarchyListener) a).hierarchyChanged(e);
        ((HierarchyListener) b).hierarchyChanged(e);
    }

    public static ItemListener add(ItemListener a, ItemListener b) {
        return (ItemListener) addInternal(a, b);
    }

    public static ItemListener remove(ItemListener l, ItemListener old) {
        return (ItemListener) removeInternal(l, old);
    }

    public void itemStateChanged(ItemEvent e) {
        ((ItemListener) a).itemStateChanged(e);
        ((ItemListener) b).itemStateChanged(e);
    }

    public static KeyListener add(KeyListener a, KeyListener b) {
        return (KeyListener) addInternal(a, b);
    }

    public static KeyListener remove(KeyListener l, KeyListener old) {
        return (KeyListener) removeInternal(l, old);
    }

    public void keyTyped(KeyEvent e) {
        ((KeyListener) a).keyTyped(e);
        ((KeyListener) b).keyTyped(e);
    }

    public void keyPressed(KeyEvent e) {
        ((KeyListener) a).keyPressed(e);
        ((KeyListener) b).keyPressed(e);
    }

    public void keyReleased(KeyEvent e) {
        ((KeyListener) a).keyReleased(e);
        ((KeyListener) b).keyReleased(e);
    }

    public static MouseListener add(MouseListener a, MouseListener b) {
        return (MouseListener) addInternal(a, b);
    }

    public static MouseListener remove(MouseListener l, MouseListener old) {
        return (MouseListener) removeInternal(l, old);
    }

    public void mouseClicked(MouseEvent e) {
        ((MouseListener) a).mouseClicked(e);
        ((MouseListener) b).mouseClicked(e);
    }

    public void mousePressed(MouseEvent e) {
        ((MouseListener) a).mousePressed(e);
        ((MouseListener) b).mousePressed(e);
    }

    public void mouseReleased(MouseEvent e) {
        ((MouseListener) a).mouseReleased(e);
        ((MouseListener) b).mouseReleased(e);
    }

    public void mouseEntered(MouseEvent e) {
        ((MouseListener) a).mouseEntered(e);
        ((MouseListener) b).mouseEntered(e);
    }

    public void mouseExited(MouseEvent e) {
        ((MouseListener) a).mouseExited(e);
        ((MouseListener) b).mouseExited(e);
    }

    public static MouseMotionListener add(MouseMotionListener a, MouseMotionListener b) {
        return (MouseMotionListener) addInternal(a, b);
    }

    public static MouseMotionListener remove(MouseMotionListener l, MouseMotionListener old) {
        return (MouseMotionListener) removeInternal(l, old);
    }

    public void mouseDragged(MouseEvent e) {
        ((MouseMotionListener) a).mouseDragged(e);
        ((MouseMotionListener) b).mouseDragged(e);
    }

    public void mouseMoved(MouseEvent e) {
        ((MouseMotionListener) a).mouseMoved(e);
        ((MouseMotionListener) b).mouseMoved(e);
    }

    public static MouseWheelListener add(MouseWheelListener a, MouseWheelListener b) {
        return (MouseWheelListener) addInternal(a, b);
    }

    public static MouseWheelListener remove(MouseWheelListener l, MouseWheelListener old) {
        return (MouseWheelListener) removeInternal(l, old);
    }

    public void mouseWheelMoved(MouseWheelEvent e) {
        ((MouseWheelListener) a).mouseWheelMoved(e);
        ((MouseWheelListener) b).mouseWheelMoved(e);
    }

    public static TextListener add(TextListener a, TextListener b) {
        return (TextListener) addInternal(a, b);
    }

    public static TextListener remove(TextListener l, TextListener old) {
        return (TextListener) removeInternal(l, old);
    }

    public void textValueChanged(TextEvent e) {
        ((TextListener) a).textValueChanged(e);
        ((TextListener) b).textValueChanged(e);
    }

    public static WindowFocusListener add(WindowFocusListener a, WindowFocusListener b) {
        return (WindowFocusListener) addInternal(a, b);
    }

    public static WindowFocusListener remove(WindowFocusListener l, WindowFocusListener old) {
        return (WindowFocusListener) removeInternal(l, old);
    }

    public void windowGainedFocus(WindowEvent e) {
        ((WindowFocusListener) a).windowGainedFocus(e);
        ((WindowFocusListener) b).windowGainedFocus(e);
    }

    public void windowLostFocus(WindowEvent e) {
        ((WindowFocusListener) a).windowLostFocus(e);
        ((WindowFocusListener) b).windowLostFocus(e);
    }

    public static WindowListener add(WindowListener a, WindowListener b) {
        return (WindowListener) addInternal(a, b);
    }

    public static WindowListener remove(WindowListener l, WindowListener old) {
        return (WindowListener) removeInternal(l, old);
    }

    public void windowOpened(WindowEvent e) {
        ((WindowListener) a).windowOpened(e);
        ((WindowListener) b).windowOpened(e);
    }

    public void windowClosing(WindowEvent e) {
        ((WindowListener) a).windowClosing(e);
        ((WindowListener) b).windowClosing(e);
    }

    public void windowClosed(WindowEvent e) {
        ((WindowListener) a).windowClosed(e);
        ((WindowListener) b).windowClosed(e);
    }

    public void windowIconified(WindowEvent e) {
        ((WindowListener) a).windowIconified(e);
        ((WindowListener) b).windowIconified(e);
    }

    public void windowDeiconified(WindowEvent e) {
        ((WindowListener) a).windowDeiconified(e);
        ((WindowListener) b).windowDeiconified(e);
    }

    public void windowActivated(WindowEvent e) {
        ((WindowListener) a).windowActivated(e);
        ((WindowListener) b).windowActivated(e);
    }

    public void windowDeactivated(WindowEvent e) {
        ((WindowListener) a).windowDeactivated(e);
        ((WindowListener) b).windowDeactivated(e);
    }

    public static WindowStateListener add(WindowStateListener a, WindowStateListener b) {
        return (WindowStateListener) addInternal(a, b);
    }

    public static WindowStateListener remove(WindowStateListener l, WindowStateListener old) {
        return (WindowStateListener) removeInternal(l, old);
    }

    public void windowStateChanged(WindowEvent e) {
        ((WindowStateListener) a).windowStateChanged(e);
        ((WindowStateListener) b).windowStateChanged(e);
    }
}
