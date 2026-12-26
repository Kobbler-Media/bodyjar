package java.awt.event;

/** Members of InputEvent that read the modifier keys, whichever of the two mask sets an event was made with. */
final class Modifiers {
    private static final int OLD = 0x3F;
    private static final int[] OLD_MASKS = {
        InputEvent.SHIFT_MASK, InputEvent.CTRL_MASK, InputEvent.META_MASK, InputEvent.ALT_MASK,
        InputEvent.ALT_GRAPH_MASK, InputEvent.BUTTON1_MASK,
    };
    private static final int[] NEW_MASKS = {
        InputEvent.SHIFT_DOWN_MASK, InputEvent.CTRL_DOWN_MASK, InputEvent.META_DOWN_MASK, InputEvent.ALT_DOWN_MASK,
        InputEvent.ALT_GRAPH_DOWN_MASK, InputEvent.BUTTON1_DOWN_MASK,
    };

    private Modifiers() {}

    static int getModifiers(InputEvent self) {
        int old = self.modifiers & OLD;
        return old != 0 ? old : translate(self.modifiers, NEW_MASKS, OLD_MASKS);
    }

    static int getModifiersEx(InputEvent self) {
        int extended = self.modifiers & ~OLD;
        return extended != 0 ? extended : translate(self.modifiers, OLD_MASKS, NEW_MASKS);
    }

    private static int translate(int modifiers, int[] from, int[] to) {
        int out = 0;
        for (int i = 0; i < from.length; i++) {
            if ((modifiers & from[i]) != 0) out |= to[i];
        }
        return out;
    }

    static boolean isShiftDown(InputEvent self) {
        return (self.getModifiers() & InputEvent.SHIFT_MASK) != 0;
    }

    static boolean isControlDown(InputEvent self) {
        return (self.getModifiers() & InputEvent.CTRL_MASK) != 0;
    }

    static boolean isMetaDown(InputEvent self) {
        return (self.getModifiers() & InputEvent.META_MASK) != 0;
    }

    static boolean isAltDown(InputEvent self) {
        return (self.getModifiers() & InputEvent.ALT_MASK) != 0;
    }

    static boolean isAltGraphDown(InputEvent self) {
        return (self.getModifiers() & InputEvent.ALT_GRAPH_MASK) != 0;
    }

    static String getModifiersExText(int modifiers) {
        return text(modifiers, new int[] {
            InputEvent.META_DOWN_MASK, InputEvent.CTRL_DOWN_MASK, InputEvent.ALT_DOWN_MASK, InputEvent.SHIFT_DOWN_MASK,
            InputEvent.ALT_GRAPH_DOWN_MASK, InputEvent.BUTTON1_DOWN_MASK, InputEvent.BUTTON2_DOWN_MASK,
            InputEvent.BUTTON3_DOWN_MASK,
        }, "Meta|Ctrl|Alt|Shift|Alt Graph|Button1|Button2|Button3");
    }

    /** The names, separated by bars, of the masks present. */
    static String text(int modifiers, int[] masks, String names) {
        StringBuffer out = new StringBuffer();
        int start = 0;
        for (int i = 0; i < masks.length; i++) {
            int bar = names.indexOf('|', start);
            int end = bar < 0 ? names.length() : bar;
            if ((modifiers & masks[i]) != 0) {
                if (out.length() > 0) out.append('+');
                out.append(names.substring(start, end));
            }
            start = end + 1;
        }
        return out.toString();
    }
}
