package java.util.regex;

import java.util.Vector;

/** A set of characters. */
abstract class Chars {
    abstract boolean has(char c);

    static final Chars ALL = new Chars() {
        boolean has(char c) {
            return true;
        }
    };

    /** Characters and ranges, each two of the string's. */
    static final class Ranges extends Chars {
        private final String pairs;

        Ranges(String pairs) {
            this.pairs = pairs;
        }

        boolean has(char c) {
            for (int i = 0; i < pairs.length(); i += 2) {
                if (c >= pairs.charAt(i) && c <= pairs.charAt(i + 1)) {
                    return true;
                }
            }
            return false;
        }
    }

    /** One character in any case. */
    static final class AnyCase extends Chars {
        private final char low;
        private final char high;
        private final boolean ascii;

        AnyCase(char from, char to, boolean unicode) {
            low = from;
            high = to;
            ascii = !unicode;
        }

        private boolean in(char c) {
            return c >= low && c <= high;
        }

        boolean has(char c) {
            if (in(c)) {
                return true;
            }
            if (ascii && c > 127) {
                return false;
            }
            char up = Character.toUpperCase(c);
            return in(up) || in(Character.toLowerCase(c)) || in(Character.toLowerCase(up));
        }
    }

    static Chars not(final Chars of) {
        return new Chars() {
            boolean has(char c) {
                return !of.has(c);
            }
        };
    }

    static Chars both(final Chars a, final Chars b) {
        return new Chars() {
            boolean has(char c) {
                return a.has(c) && b.has(c);
            }
        };
    }

    static Chars any(final Vector of) {
        if (of.size() == 1) {
            return (Chars) of.elementAt(0);
        }
        return new Chars() {
            boolean has(char c) {
                for (int i = 0; i < of.size(); i++) {
                    if (((Chars) of.elementAt(i)).has(c)) {
                        return true;
                    }
                }
                return false;
            }
        };
    }

    private static Chars unicode(final int kinds) {
        return new Chars() {
            boolean has(char c) {
                return (kinds >> Character.getType(c) & 1) != 0;
            }
        };
    }

    private static final Chars DIGIT = new Ranges("09");
    private static final Chars WORD = new Ranges("azAZ09__");
    private static final Chars SPACE = new Ranges("  \t\r");

    /** {@code \d}, {@code \w} or {@code \s}, or what is not in them for the capital; else null. */
    static Chars escaped(char c) {
        Chars of = c == 'd' || c == 'D' ? DIGIT : c == 'w' || c == 'W' ? WORD : c == 's' || c == 'S' ? SPACE : null;
        return of != null && c < 'a' ? not(of) : of;
    }

    private static final String LETTERS = "LuLlLtLmLoMnMeMcNdNlNoZsZlZpCcCf  CoCsPdPsPePcPoSmScSkSoPiPf";

    /** The set of {@code \p{name}}, or null if there is none. */
    static Chars named(String name) {
        String[] posix = {
            "Lower", "az", "Upper", "AZ", "ASCII", "\0\177", "Alpha", "azAZ", "Digit", "09", "Alnum", "azAZ09",
            "Punct", "!/:@[`{~", "Graph", "!~", "Print", " ~", "Blank", "  \t\t", "Cntrl", "\0\37\177\177",
            "XDigit", "09afAF", "Space", "  \t\r", "L1", "\0\377"
        };
        for (int i = 0; i < posix.length; i += 2) {
            if (posix[i].equals(name)) {
                return new Ranges(posix[i + 1]);
            }
        }
        if (name.startsWith("Is") || name.startsWith("In")) {
            name = name.substring(2);
        }
        if (name.equals("LD")) {
            return unicode(0x23e);
        }
        int kinds = 0;
        for (int i = 0; i < LETTERS.length(); i += 2) {
            boolean whole = name.length() == 1 && LETTERS.charAt(i) == name.charAt(0);
            if (whole || name.length() == 2 && LETTERS.startsWith(name, i)) {
                kinds |= 1 << i / 2 + 1;
            }
        }
        return kinds == 0 ? null : unicode(kinds);
    }
}
