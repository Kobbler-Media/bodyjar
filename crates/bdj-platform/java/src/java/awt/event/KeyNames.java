package java.awt.event;

/** Members of KeyEvent that put keys into words. */
final class KeyNames {
    private static final String NAMES =
        "|3:Cancel|8:Backspace|9:Tab|10:Enter|12:Clear|16:Shift|17:Ctrl|18:Alt|19:Pause|20:Caps Lock|"
        + "21:Kana|24:Final|25:Kanji|27:Escape|28:Convert|29:No Convert|30:Accept|31:Mode Change|"
        + "32:Space|33:Page Up|34:Page Down|35:End|36:Home|37:Left|38:Up|39:Right|40:Down|44:Comma|"
        + "45:Minus|46:Period|47:Slash|59:Semicolon|61:Equals|91:Open Bracket|92:Back Slash|"
        + "93:Close Bracket|106:NumPad *|107:NumPad +|108:NumPad ,|109:NumPad -|110:NumPad .|"
        + "111:NumPad /|127:Delete|128:Dead Grave|129:Dead Acute|130:Dead Circumflex|131:Dead Tilde|"
        + "132:Dead Macron|133:Dead Breve|134:Dead Above Dot|135:Dead Diaeresis|136:Dead Above Ring|"
        + "137:Dead Double Acute|138:Dead Caron|139:Dead Cedilla|140:Dead Ogonek|141:Dead Iota|"
        + "142:Dead Voiced Sound|143:Dead Semivoiced Sound|144:Num Lock|145:Scroll Lock|150:Ampersand|"
        + "151:Asterisk|152:Double Quote|153:Less|154:Print Screen|155:Insert|156:Help|157:Meta|"
        + "160:Greater|161:Left Brace|162:Right Brace|192:Back Quote|222:Quote|224:Up|225:Down|"
        + "226:Left|227:Right|240:Alphanumeric|241:Katakana|242:Hiragana|243:Full-Width|244:Half-Width|"
        + "245:Roman Characters|256:All Candidates|257:Previous Candidate|258:Code Input|"
        + "259:Japanese Katakana|260:Japanese Hiragana|261:Japanese Roman|262:Kana Lock|"
        + "263:Input Method On/Off|512:At|513:Colon|514:Circumflex|515:Dollar|516:Euro|"
        + "517:Exclamation Mark|518:Inverted Exclamation Mark|519:Left Parenthesis|520:Number Sign|"
        + "521:Plus|522:Right Parenthesis|523:Underscore|524:Windows|525:Context Menu|65312:Compose|"
        + "65368:Begin|65406:Alt Graph|65480:Stop|65481:Again|65482:Props|65483:Undo|65485:Copy|"
        + "65487:Paste|65488:Find|65489:Cut|";

    private KeyNames() {}

    static String getKeyText(int code) {
        if (code >= KeyEvent.VK_NUMPAD0 && code <= KeyEvent.VK_NUMPAD9) return "NumPad-" + (code - KeyEvent.VK_NUMPAD0);
        if (code >= KeyEvent.VK_F1 && code <= KeyEvent.VK_F12) return "F" + (code - KeyEvent.VK_F1 + 1);
        if (code >= KeyEvent.VK_F13 && code <= KeyEvent.VK_F24) return "F" + (code - KeyEvent.VK_F13 + 13);
        if (code >= KeyEvent.VK_0 && code <= KeyEvent.VK_9 || code >= KeyEvent.VK_A && code <= KeyEvent.VK_Z) {
            return String.valueOf((char) code);
        }
        String key = "|" + code + ":";
        int at = NAMES.indexOf(key);
        if (at < 0) return "Unknown keyCode: 0x" + Integer.toHexString(code);
        return NAMES.substring(at + key.length(), NAMES.indexOf('|', at + 1));
    }

    static String getKeyModifiersText(int modifiers) {
        return Modifiers.text(modifiers, new int[] {
            InputEvent.META_MASK, InputEvent.CTRL_MASK, InputEvent.ALT_MASK, InputEvent.SHIFT_MASK,
            InputEvent.ALT_GRAPH_MASK, InputEvent.BUTTON1_MASK,
        }, "Meta|Ctrl|Alt|Shift|Alt Graph|Button1");
    }

    static String paramString(KeyEvent self) {
        String id;
        switch (self.getID()) {
            case KeyEvent.KEY_PRESSED: id = "KEY_PRESSED"; break;
            case KeyEvent.KEY_RELEASED: id = "KEY_RELEASED"; break;
            case KeyEvent.KEY_TYPED: id = "KEY_TYPED"; break;
            default: id = "unknown type";
        }
        String out = id + ",keyCode=" + self.getKeyCode() + ",keyText=" + getKeyText(self.getKeyCode())
            + ",keyChar=" + character(self.getKeyChar());
        if (self.getModifiers() != 0) out += ",modifiers=" + getKeyModifiersText(self.getModifiers());
        int extended = self.getModifiersEx();
        if (extended != 0) out += ",extModifiers=" + Modifiers.getModifiersExText(extended);
        return out + ",keyLocation=" + location(self.getKeyLocation());
    }

    private static String character(char c) {
        switch (c) {
            case KeyEvent.CHAR_UNDEFINED: return "Undefined keyChar";
            case '\b':
            case '\t':
            case '\n':
            case KeyEvent.VK_ESCAPE:
            case KeyEvent.VK_DELETE: return getKeyText(c);
            default: return "'" + c + "'";
        }
    }

    private static String location(int location) {
        switch (location) {
            case KeyEvent.KEY_LOCATION_STANDARD: return "KEY_LOCATION_STANDARD";
            case KeyEvent.KEY_LOCATION_LEFT: return "KEY_LOCATION_LEFT";
            case KeyEvent.KEY_LOCATION_RIGHT: return "KEY_LOCATION_RIGHT";
            case KeyEvent.KEY_LOCATION_NUMPAD: return "KEY_LOCATION_NUMPAD";
            default: return "KEY_LOCATION_UNKNOWN";
        }
    }
}
