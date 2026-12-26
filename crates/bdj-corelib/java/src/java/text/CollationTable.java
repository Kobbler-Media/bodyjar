package java.text;

import java.util.Enumeration;
import java.util.Hashtable;
import java.util.Vector;

/**
 * The orders a rule string gives to characters and to groups of them. An order holds a primary weight in its high
 * half, then a secondary and a tertiary one in a byte each.
 */
final class CollationTable {
    /** The primary weight of characters without a rule; a second order with the character itself follows it. */
    private static final int UNRULED = 0x7fff;
    private static final String RELATIONS = "=,;<&";

    private static final class Entry {
        final String text;
        final char relation;
        /** Sorts as if followed by this. */
        final String expansion;

        Entry(String text, char relation, String expansion) {
            this.text = text;
            this.relation = relation;
            this.expansion = expansion;
        }
    }

    private final Vector entries = new Vector();
    private final Hashtable orders = new Hashtable();
    private int longest = 1;

    CollationTable(String rules) throws ParseException {
        read(rules);
        number();
    }

    private void read(String rules) throws ParseException {
        int[] at = {0};
        int insert = 0;
        String expansion = "";
        while (skipSpaces(rules, at)) {
            int start = at[0];
            char relation = rules.charAt(start);
            if (relation == '@' || relation == '!') {
                at[0]++;
                continue;
            }
            if (RELATIONS.indexOf(relation) < 0) {
                throw new ParseException("missing relation (=,;<&) : " + rules.substring(start), start);
            }
            at[0]++;
            String text = text(rules, at);
            if (text.length() == 0) {
                throw new ParseException("missing characters : " + rules.substring(start), start);
            }
            String extension = "";
            if (skipSpaces(rules, at) && rules.charAt(at[0]) == '/') {
                at[0]++;
                extension = text(rules, at);
            }
            if (relation == '&') {
                int[] found = find(text);
                if (found == null) {
                    throw new ParseException("attempt to insert rules after characters not yet in them : " + text, start);
                }
                insert = found[0] + 1;
                expansion = text.substring(found[1]);
                continue;
            }
            for (int i = 0; i < entries.size(); i++) {
                if (((Entry) entries.elementAt(i)).text.equals(text)) {
                    entries.removeElementAt(i);
                    insert -= i < insert ? 1 : 0;
                    break;
                }
            }
            entries.insertElementAt(new Entry(text, relation, expansion + extension), insert++);
        }
    }

    /** The entry for the longest start of {@code text} that has one, and that start's length. */
    private int[] find(String text) {
        for (int n = text.length(); n > 0; n--) {
            for (int i = 0; i < entries.size(); i++) {
                if (((Entry) entries.elementAt(i)).text.equals(text.substring(0, n))) {
                    return new int[] {i, n};
                }
            }
        }
        return null;
    }

    private static boolean skipSpaces(String rules, int[] at) {
        while (at[0] < rules.length() && Character.isWhitespace(rules.charAt(at[0]))) {
            at[0]++;
        }
        return at[0] < rules.length();
    }

    /** Characters up to the next relation; quotes take any character literally. */
    private static String text(String rules, int[] at) throws ParseException {
        StringBuffer out = new StringBuffer();
        boolean quoted = false;
        for (; at[0] < rules.length(); at[0]++) {
            char c = rules.charAt(at[0]);
            if (c == '\'') {
                if (at[0] + 1 < rules.length() && rules.charAt(at[0] + 1) == '\'') {
                    out.append(c);
                    at[0]++;
                } else {
                    quoted = !quoted;
                }
            } else if (quoted) {
                out.append(c);
            } else if (RELATIONS.indexOf(c) >= 0 || c == '/') {
                break;
            } else if (!Character.isWhitespace(c)) {
                out.append(c);
            }
        }
        if (quoted) {
            throw new ParseException("unterminated quote", at[0]);
        }
        return Decompositions.of(out.toString());
    }

    private void number() {
        int primary = 0;
        int secondary = 0;
        int tertiary = 0;
        for (int i = 0; i < entries.size(); i++) {
            Entry e = (Entry) entries.elementAt(i);
            if (e.relation == '<') {
                primary++;
                secondary = 0;
                tertiary = 0;
            } else if (e.relation == ';') {
                secondary = Math.min(255, secondary + 1);
                tertiary = 0;
            } else if (e.relation == ',') {
                tertiary = Math.min(255, tertiary + 1);
            }
            longest = Math.max(longest, e.text.length());
            orders.put(e.text, new int[] {primary << 16 | secondary << 8 | tertiary});
        }
        for (int i = 0; i < entries.size(); i++) {
            Entry e = (Entry) entries.elementAt(i);
            if (e.expansion.length() > 0) {
                int[] own = (int[]) orders.get(e.text);
                orders.put(e.text, join(own, orders(e.expansion, null)));
            }
        }
        entries.removeAllElements();
    }

    int maxExpansion(int last) {
        int longest = 1;
        for (Enumeration all = orders.elements(); all.hasMoreElements();) {
            int[] each = (int[]) all.nextElement();
            longest = each[each.length - 1] == last ? Math.max(longest, each.length) : longest;
        }
        return longest;
    }

    private static int[] join(int[] a, int[] b) {
        int[] out = new int[a.length + b.length];
        System.arraycopy(a, 0, out, 0, a.length);
        System.arraycopy(b, 0, out, a.length, b.length);
        return out;
    }

    /** The orders of {@code s}; {@code offsets}, unless null, gets the index in {@code s} each comes from and the end. */
    int[] orders(String s, Vector offsets) {
        int[] out = new int[2 * s.length() + 8];
        int n = 0;
        for (int at = 0; at < s.length();) {
            int[] found = null;
            int length = Math.min(longest, s.length() - at);
            while (length > 0 && (found = (int[]) orders.get(s.substring(at, at + length))) == null) {
                length--;
            }
            if (found == null) {
                String parts = Decompositions.of(s.substring(at, at + 1));
                length = 1;
                found = parts.length() > 1 ? orders(parts, null) : new int[] {UNRULED << 16, s.charAt(at) << 16};
            }
            if (n + found.length > out.length) {
                out = join(out, new int[out.length + found.length]);
            }
            for (int i = 0; i < found.length; i++) {
                out[n++] = found[i];
                if (offsets != null) {
                    offsets.addElement(new Integer(at));
                }
            }
            at += length;
        }
        if (offsets != null) {
            offsets.addElement(new Integer(s.length()));
        }
        int[] exact = new int[n];
        System.arraycopy(out, 0, exact, 0, n);
        return exact;
    }
}
