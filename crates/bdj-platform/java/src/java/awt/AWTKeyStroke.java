package java.awt;

import java.awt.event.InputEvent;
import java.awt.event.KeyEvent;

/** A key with modifiers, pressed, released or typed. */
public class AWTKeyStroke implements java.io.Serializable {
    private static final String[] NAMES = {"shift", "ctrl", "meta", "alt", "altGraph"};
    private static final int[] OLD = {
        InputEvent.SHIFT_MASK, InputEvent.CTRL_MASK, InputEvent.META_MASK, InputEvent.ALT_MASK, InputEvent.ALT_GRAPH_MASK,
    };
    private static final int[] NEW = {
        InputEvent.SHIFT_DOWN_MASK, InputEvent.CTRL_DOWN_MASK, InputEvent.META_DOWN_MASK, InputEvent.ALT_DOWN_MASK,
        InputEvent.ALT_GRAPH_DOWN_MASK,
    };

    private final char keyChar;
    private final int keyCode;
    private final int modifiers;
    private final boolean onKeyRelease;

    protected AWTKeyStroke() {
        this(KeyEvent.CHAR_UNDEFINED, KeyEvent.VK_UNDEFINED, 0, false);
    }

    protected AWTKeyStroke(char keyChar, int keyCode, int modifiers, boolean onKeyRelease) {
        this.keyChar = keyChar;
        this.keyCode = keyCode;
        this.modifiers = both(modifiers);
        this.onKeyRelease = onKeyRelease;
    }

    /** Every modifier in both of its masks, so that strokes made with either are equal. */
    private static int both(int modifiers) {
        int out = modifiers;
        for (int i = 0; i < OLD.length; i++) {
            if ((modifiers & (OLD[i] | NEW[i])) != 0) out |= OLD[i] | NEW[i];
        }
        return out;
    }

    public static AWTKeyStroke getAWTKeyStroke(char keyChar) {
        return new AWTKeyStroke(keyChar, KeyEvent.VK_UNDEFINED, 0, false);
    }

    public static AWTKeyStroke getAWTKeyStroke(Character keyChar, int modifiers) {
        if (keyChar == null) throw new IllegalArgumentException("keyChar cannot be null");
        return new AWTKeyStroke(keyChar.charValue(), KeyEvent.VK_UNDEFINED, modifiers, false);
    }

    public static AWTKeyStroke getAWTKeyStroke(int keyCode, int modifiers) {
        return getAWTKeyStroke(keyCode, modifiers, false);
    }

    public static AWTKeyStroke getAWTKeyStroke(int keyCode, int modifiers, boolean onKeyRelease) {
        return new AWTKeyStroke(KeyEvent.CHAR_UNDEFINED, keyCode, modifiers, onKeyRelease);
    }

    public static AWTKeyStroke getAWTKeyStrokeForEvent(KeyEvent e) {
        if (e.getID() == KeyEvent.KEY_TYPED) return getAWTKeyStroke(new Character(e.getKeyChar()), e.getModifiers());
        return getAWTKeyStroke(e.getKeyCode(), e.getModifiers(), e.getID() == KeyEvent.KEY_RELEASED);
    }

    public final char getKeyChar() {
        return keyChar;
    }

    public final int getKeyCode() {
        return keyCode;
    }

    public final int getModifiers() {
        return modifiers;
    }

    public final boolean isOnKeyRelease() {
        return onKeyRelease;
    }

    public final int getKeyEventType() {
        if (keyCode == KeyEvent.VK_UNDEFINED) return KeyEvent.KEY_TYPED;
        return onKeyRelease ? KeyEvent.KEY_RELEASED : KeyEvent.KEY_PRESSED;
    }

    public int hashCode() {
        return (keyChar + 1) * (2 * (keyCode + 1)) * (modifiers + 1) + (onKeyRelease ? 1 : 2);
    }

    public final boolean equals(Object o) {
        if (!(o instanceof AWTKeyStroke)) return false;
        AWTKeyStroke k = (AWTKeyStroke) o;
        return k.keyChar == keyChar && k.keyCode == keyCode && k.modifiers == modifiers && k.onKeyRelease == onKeyRelease;
    }

    public String toString() {
        String prefix = "";
        for (int i = 0; i < OLD.length; i++) {
            if ((modifiers & OLD[i]) != 0) prefix += NAMES[i] + " ";
        }
        if (keyCode == KeyEvent.VK_UNDEFINED) return prefix + "typed " + keyChar;
        return prefix + (onKeyRelease ? "released " : "pressed ") + KeyEvent.getKeyText(keyCode).toUpperCase();
    }
}
