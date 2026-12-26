package java.text;

/** Finds where a character with its combining marks ends; the other kinds of boundary build on it. */
class CharacterBreaks {
    /** Characters written without spaces between words. */
    static final int KANJI = 1;
    static final int HIRAGANA = 2;
    static final int KATAKANA = 3;
    static final int HANGUL = 4;

    /** The boundary after {@code from}, which is before the end. */
    int next(String s, int from) {
        return character(s, from);
    }

    static int character(String s, int from) {
        int at = lineEnd(s, from);
        if (at > from) {
            return at;
        }
        at = from + 1;
        if (at < s.length() && s.charAt(from) >> 10 == 0x36 && s.charAt(at) >> 10 == 0x37) {
            at++;
        }
        while (at < s.length() && isCombining(s.charAt(at))) {
            at++;
        }
        return at;
    }

    /** The index after a line break at {@code at}, or {@code at} if there is none. */
    static int lineEnd(String s, int at) {
        if (s.startsWith("\r\n", at)) {
            return at + 2;
        }
        return at < s.length() && "\n\r\f\u0085\u2028\u2029".indexOf(s.charAt(at)) >= 0 ? at + 1 : at;
    }

    static boolean isCombining(char c) {
        return c >= 0x300 && c <= 0x36f || c >= 0x483 && c <= 0x487 || c >= 0x591 && c <= 0x5bd || c >= 0x20d0 && c <= 0x20dc
                || c == 0x3099 || c == 0x309a || c >= 0xfe00 && c <= 0xfe0f || c >= 0xfe20 && c <= 0xfe2f;
    }

    static boolean isSpace(char c) {
        return c == ' ' || c == '\t' || c == '\u3000' || c >= 0x2000 && c <= 0x200b;
    }

    static boolean isDigit(char c) {
        return c >= '0' && c <= '9' || c > 127 && Character.isDigit(c);
    }

    /** A letter of a script that puts spaces between words, or a mark inside such words. */
    static boolean isLetter(char c) {
        return c == '_' || c == '\u00ad' || isCombining(c) || script(c) == 0 && (Character.isLetter(c)
                // java.lang.Character knows only ASCII letters.
                || c >= 0xc0 && c < 0x2000 && c != 0xd7 && c != 0xf7);
    }

    static int script(char c) {
        if (c < 0x1100) {
            return 0;
        }
        if (c >= 0x4e00 && c <= 0x9fff || c >= 0x3400 && c <= 0x4dbf || c >= 0xf900 && c <= 0xfaff || c == 0x3005) {
            return KANJI;
        }
        if (c >= 0x3041 && c <= 0x309e) {
            return HIRAGANA;
        }
        if (c >= 0x30a1 && c <= 0x30fe && c != 0x30fb || c >= 0xff66 && c <= 0xff9f) {
            return KATAKANA;
        }
        return c >= 0xac00 && c <= 0xd7a3 || c <= 0x11ff ? HANGUL : 0;
    }

    /** The end of a number with its separators, or {@code from} if there is no digit. */
    static int number(String s, int from) {
        int at = from;
        while (at < s.length() && (isDigit(s.charAt(at))
                || at > from && at + 1 < s.length() && ".,".indexOf(s.charAt(at)) >= 0 && isDigit(s.charAt(at + 1)))) {
            at++;
        }
        return at;
    }
}
