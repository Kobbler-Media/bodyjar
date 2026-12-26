package java.text;

/** The order of every locale, as rules for {@link RuleBasedCollator}. */
final class DefaultRules {
    /** Differ from nothing at all but themselves: "co-op" sorts right after "coop". */
    private static final String SPACES = " \u00a0\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u3000\ufeff\r\t\n\f"
            + "\u000b\u0301\u0300\u0306\u0302\u030c\u030a\u030d\u0308\u030b\u0303\u0307\u0304\u0337\u0327\u0328\u0323\u0332"
            + "-\u00ad\u2010\u2011\u2012\u2013\u2014\u2015\u2212";
    private static final String SYMBOLS = "_\u00af,;:!\u00a1?\u00bf/.\u00b4`^\u00a8~\u00b7\u00b8'\"\u00ab\u00bb()[]{}\u00a7\u00b6\u00a9\u00ae@\u00a4"
            + "\u00a2$\u20ac\u00a3\u00a5*\\&#%+\u00b1\u00f7\u00d7<=>\u00ac|\u00a6\u00b0\u00b50123456789\u00bc\u00bd\u00be";
    private static final String LETTERS = "abcd\u00f0efghijklmnopqrstuvwxyz";
    private static final String LIGATURES = "&AE,\u00c6&AE,\u00e6&OE,\u0152&OE,\u0153&TH,\u00de&TH,\u00fe&SS,\u00df";

    private DefaultRules() {}

    static String text() {
        StringBuffer out = new StringBuffer();
        for (char c = 1; c < 0xa0; c++) {
            if ((c < ' ' || c > '~') && SPACES.indexOf(c) < 0) {
                append('=', c, out);
            }
        }
        append('=', '\u200b', out);
        append('=', '\u200c', out);
        append('=', '\u200d', out);
        for (int i = 0; i < SPACES.length(); i++) {
            append(';', SPACES.charAt(i), out);
        }
        for (int i = 0; i < SYMBOLS.length(); i++) {
            append('<', SYMBOLS.charAt(i), out);
        }
        for (int i = 0; i < LETTERS.length(); i++) {
            append('<', LETTERS.charAt(i), out);
            append(',', Character.toUpperCase(LETTERS.charAt(i)), out);
        }
        return out.append(LIGATURES).toString();
    }

    private static void append(char relation, char c, StringBuffer out) {
        out.append(relation);
        if (c == '\'') {
            out.append("''");
        } else if (Character.isLetterOrDigit(c)) {
            out.append(c);
        } else {
            out.append('\'').append(c).append('\'');
        }
    }
}
