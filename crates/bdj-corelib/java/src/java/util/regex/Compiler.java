package java.util.regex;

import java.util.Vector;

/** Turns the text of a pattern into nodes. Each part is built from its last node to its first. */
final class Compiler {
    private final String text;
    private int at;
    private int flags;
    int groups = 1;
    int loops;
    int runs;
    final Node.Memory memory = new Node.Memory();

    Compiler(String text, int flags) {
        this.text = text;
        this.flags = flags;
    }

    /** Pieces in a row; linking them gives nodes. */
    private static final class Row {
        final Vector nodes = new Vector();

        void add(Node n) {
            nodes.addElement(n);
        }

        /** The first node, once the last leads to {@code after}. */
        Node link(Node after) {
            Node next = after;
            for (int i = nodes.size() - 1; i >= 0; i--) {
                Node n = (Node) nodes.elementAt(i);
                Object last = n;
                if (n instanceof Piece) {
                    n = ((Piece) n).link(next);
                } else {
                    ((Node) last).next = next;
                }
                next = n;
            }
            return next;
        }
    }

    /** What stands for several nodes until it is linked. */
    private abstract static class Piece extends Node {
        abstract Node link(Node after);

        Node step(Matcher m) {
            throw new IllegalStateException();
        }

        int longest() {
            throw new IllegalStateException();
        }
    }

    private PatternSyntaxException wrong(String what, int index) {
        return new PatternSyntaxException(what, text, index);
    }

    private boolean on(int flag) {
        return (flags & flag) != 0;
    }

    Node compile() {
        Node end = new Node.End();
        if (on(Pattern.LITERAL)) {
            Row row = new Row();
            for (at = 0; at < text.length(); at++) {
                row.add(one(text.charAt(at)));
            }
            return row.link(end);
        }
        Node all = choice().link(end);
        if (at < text.length()) {
            throw wrong("Unmatched closing ')'", at - 1);
        }
        return all;
    }

    private Node one(char c) {
        return on(Pattern.CASE_INSENSITIVE) ? new Node.One(set(c, c)) : (Node) new Node.Literal(String.valueOf(c));
    }

    private Chars set(char from, char to) {
        return on(Pattern.CASE_INSENSITIVE)
                ? new Chars.AnyCase(from, to, on(Pattern.UNICODE_CASE))
                : (Chars) new Chars.Ranges("" + from + to);
    }

    private int peek() {
        if (on(Pattern.COMMENTS)) {
            while (at < text.length()) {
                char c = text.charAt(at);
                if (c == '#') {
                    while (at < text.length() && text.charAt(at) != '\n') {
                        at++;
                    }
                } else if (c <= ' ') {
                    at++;
                } else {
                    break;
                }
            }
        }
        return at < text.length() ? text.charAt(at) : -1;
    }

    private Piece choice() {
        final Vector ways = new Vector();
        ways.addElement(row());
        while (peek() == '|') {
            at++;
            ways.addElement(row());
        }
        return new Piece() {
            Node link(Node after) {
                if (ways.size() == 1) {
                    return ((Row) ways.elementAt(0)).link(after);
                }
                Node[] nodes = new Node[ways.size()];
                for (int i = 0; i < nodes.length; i++) {
                    nodes[i] = ((Row) ways.elementAt(i)).link(after);
                }
                return new Node.Choice(nodes);
            }
        };
    }

    private Row row() {
        Row row = new Row();
        while (true) {
            int c = peek();
            if (c < 0 || c == '|' || c == ')') {
                return row;
            }
            Node atom = atom((char) c);
            if (atom != null) {
                row.add(repeated(atom));
            }
        }
    }

    private Node atom(char c) {
        at++;
        switch (c) {
            case '(':
                return group();
            case '[':
                return new Node.One(chars());
            case '.':
                return new Node.One(on(Pattern.DOTALL) ? Chars.ALL : Chars.not(new Chars.Ranges(
                        on(Pattern.UNIX_LINES) ? "\n\n" : "\n\n\r\r\u0085\u0085\u2028\u2029")));
            case '^':
                return new Node.At(on(Pattern.MULTILINE) ? '^' : 'A', on(Pattern.UNIX_LINES));
            case '$':
                return new Node.At(on(Pattern.MULTILINE) ? '$' : 'Z', on(Pattern.UNIX_LINES));
            case '*':
            case '+':
            case '?':
                throw wrong("Dangling meta character '" + c + "'", at - 1);
            case '\\':
                return escape();
            default:
                return one(c);
        }
    }

    private Node escape() {
        if (at >= text.length()) {
            throw wrong("Unexpected internal error", at);
        }
        char c = text.charAt(at);
        if (c >= '1' && c <= '9') {
            int group = c - '0';
            at++;
            // More digits belong to it while there are as many groups.
            while (at < text.length() && Character.digit(text.charAt(at), 10) >= 0
                    && group * 10 + text.charAt(at) - '0' < groups) {
                group = group * 10 + text.charAt(at++) - '0';
            }
            // One that never matched can only fail.
            memory.back = true;
            return group < groups ? new Node.Back(group, on(Pattern.CASE_INSENSITIVE))
                    : (Node) new Node.One(Chars.not(Chars.ALL));
        }
        if ("AzZGbB".indexOf(c) >= 0) {
            at++;
            return new Node.At(c, on(Pattern.UNIX_LINES));
        }
        if (c == 'Q') {
            at++;
            int end = text.indexOf("\\E", at);
            final Row row = new Row();
            for (int stop = end < 0 ? text.length() : end; at < stop; at++) {
                row.add(one(text.charAt(at)));
            }
            at = end < 0 ? at : end + 2;
            if (row.nodes.isEmpty()) {
                return null;
            }
            // A quantifier after it is of its last character.
            Node last = (Node) row.nodes.lastElement();
            row.nodes.removeElementAt(row.nodes.size() - 1);
            final Node repeated = repeated(last);
            return new Piece() {
                Node link(Node after) {
                    row.add(repeated);
                    return row.link(after);
                }
            };
        }
        Chars set = escapedSet();
        return set != null ? new Node.One(set) : one(escapedChar());
    }

    /** The set after a backslash, or null if it is one character. */
    private Chars escapedSet() {
        char c = text.charAt(at);
        Chars set = Chars.escaped(c);
        if (set != null) {
            at++;
            return set;
        }
        if (c != 'p' && c != 'P') {
            return null;
        }
        int start = ++at;
        if (start >= text.length()) {
            throw wrong("Illegal/unsupported escape sequence", start - 1);
        }
        String name;
        if (text.charAt(start) == '{') {
            int end = text.indexOf('}', start);
            if (end < 0) {
                throw wrong("Unclosed character family", text.length() - 1);
            }
            name = text.substring(start + 1, end);
            at = end + 1;
        } else {
            name = text.substring(start, start + 1);
            at++;
        }
        set = Chars.named(name);
        if (set == null) {
            throw wrong("Unknown character property name {" + name + "}", at - 1);
        }
        if (on(Pattern.CASE_INSENSITIVE) && (name.equals("Lower") || name.equals("Upper"))) {
            set = Chars.named("Alpha");
        }
        return c == 'p' ? set : Chars.not(set);
    }

    private char escapedChar() {
        char c = text.charAt(at++);
        int known = "tnrfae".indexOf(c);
        if (known >= 0) {
            return "\t\n\r\f\u0007\u001b".charAt(known);
        }
        if (c == 'x' || c == 'u') {
            int length = c == 'x' ? 2 : 4;
            int value = 0;
            for (int i = 0; i < length; i++) {
                int digit = at < text.length() ? Character.digit(text.charAt(at), 16) : -1;
                if (digit < 0) {
                    throw wrong(c == 'x' ? "Illegal hexadecimal escape sequence" : "Illegal Unicode escape sequence", at);
                }
                value = value * 16 + digit;
                at++;
            }
            return (char) value;
        }
        if (c == '0') {
            int value = 0;
            int digits = 0;
            while (digits < 3 && at < text.length() && text.charAt(at) >= '0' && text.charAt(at) <= '7'
                    && value * 8 + text.charAt(at) - '0' <= 0377) {
                value = value * 8 + text.charAt(at++) - '0';
                digits++;
            }
            if (digits == 0) {
                throw wrong("Illegal octal escape sequence", at);
            }
            return (char) value;
        }
        if (c == 'c') {
            if (at >= text.length()) {
                throw wrong("Illegal control escape sequence", at);
            }
            return (char) (text.charAt(at++) ^ 64);
        }
        if (c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z') {
            throw wrong("Illegal/unsupported escape sequence", at - 1);
        }
        return c;
    }

    /** What is between brackets, past the first. */
    private Chars chars() {
        boolean not = at < text.length() && text.charAt(at) == '^';
        if (not) {
            at++;
        }
        Vector any = new Vector();
        Chars all = null;
        boolean first = true;
        while (true) {
            int c = peek();
            if (c < 0) {
                throw wrong("Unclosed character class", text.length() - 1);
            }
            if (c == ']' && !first) {
                at++;
                break;
            }
            first = false;
            if (c == '&' && text.startsWith("&&", at)) {
                at += 2;
                Chars left = any.isEmpty() ? all : Chars.any(any);
                all = all == null || any.isEmpty() ? left : Chars.both(all, left);
                any = new Vector();
                first = false;
                continue;
            }
            if (c == '[') {
                at++;
                any.addElement(chars());
                continue;
            }
            Chars set = null;
            char from = (char) c;
            at++;
            if (c == '\\') {
                if (at >= text.length()) {
                    throw wrong("Unclosed character class", text.length() - 1);
                }
                if (text.charAt(at) == 'Q') {
                    int end = text.indexOf("\\E", at);
                    int stop = end < 0 ? text.length() : end;
                    for (at++; at < stop; at++) {
                        any.addElement(set(text.charAt(at), text.charAt(at)));
                    }
                    at = end < 0 ? at : end + 2;
                    continue;
                }
                set = escapedSet();
                from = set == null ? escapedChar() : from;
            }
            if (set != null) {
                any.addElement(set);
                continue;
            }
            char to = from;
            if (at + 1 < text.length() && text.charAt(at) == '-' && "[]".indexOf(text.charAt(at + 1)) < 0) {
                at++;
                to = text.charAt(at++);
                if (to == '\\') {
                    to = escapedChar();
                }
                if (to < from) {
                    throw wrong("Illegal character range", at - 1);
                }
            }
            any.addElement(set(from, to));
        }
        Chars right = any.isEmpty() ? null : Chars.any(any);
        Chars out = all == null ? right : right == null ? all : Chars.both(all, right);
        return not ? Chars.not(out) : out;
    }

    private Node group() {
        final int saved = flags;
        int kind = -1;
        int capture = 0;
        if (at < text.length() && text.charAt(at) == '?') {
            String[] openings = {"?>", "?=", "?!", "?<=", "?<!"};
            for (int i = 0; i < openings.length; i++) {
                if (text.startsWith(openings[i], at)) {
                    kind = i;
                    at += openings[i].length();
                }
            }
            if (kind < 0) {
                at++;
                if (options()) {
                    return null;
                }
            }
        } else {
            capture = groups++;
        }
        final Piece body = choice();
        if (peek() != ')') {
            throw wrong("Unclosed group", text.length());
        }
        at++;
        flags = saved;
        if (kind >= 0) {
            boolean behind = kind >= Node.Part.BEHIND;
            memory.parts = true;
            memory.behind |= behind;
            return new Node.Part(body.link(new Node.PartEnd(behind)), kind);
        }
        if (capture == 0) {
            return body;
        }
        final int slot = capture * 2;
        return new Piece() {
            Node link(Node after) {
                Node end = new Node.Mark(slot + 1);
                end.next = after;
                Node start = new Node.Mark(slot);
                start.next = body.link(end);
                return start;
            }
        };
    }

    /** Flags after {@code (?}; true if they are for the rest of the enclosing group, not for one of their own. */
    private boolean options() {
        boolean set = true;
        for (; at < text.length(); at++) {
            char c = text.charAt(at);
            if (c == ':' || c == ')') {
                at++;
                return c == ')';
            }
            int which = "idmsux".indexOf(c);
            if (c == '-') {
                set = false;
            } else if (which < 0) {
                throw wrong("Unknown inline modifier", at);
            } else {
                int[] values = {Pattern.CASE_INSENSITIVE, Pattern.UNIX_LINES, Pattern.MULTILINE, Pattern.DOTALL,
                    Pattern.UNICODE_CASE, Pattern.COMMENTS};
                flags = set ? flags | values[which] : flags & ~values[which];
            }
        }
        throw wrong("Unknown inline modifier", at);
    }

    private Node repeated(Node atom) {
        while (true) {
            int c = peek();
            int min = c == '+' ? 1 : 0;
            int max = c == '?' ? 1 : Node.MANY;
            if (c == '{') {
                int close = text.indexOf('}', at);
                int comma = text.indexOf(',', at);
                if (at + 1 >= text.length() || Character.digit(text.charAt(at + 1), 10) < 0) {
                    throw wrong("Illegal repetition", at);
                }
                if (close < 0) {
                    throw wrong("Unclosed counted closure", text.length());
                }
                boolean open = comma >= 0 && comma < close;
                min = count(at + 1, open ? comma : close);
                max = !open ? min : comma + 1 == close ? Node.MANY : count(comma + 1, close);
                if (max < min) {
                    throw wrong("Illegal repetition range", close);
                }
                at = close;
            } else if (c != '*' && c != '+' && c != '?') {
                return atom;
            }
            at++;
            char mode = 0;
            if (at < text.length() && (text.charAt(at) == '?' || text.charAt(at) == '+')) {
                mode = text.charAt(at++);
            }
            atom = repeat(atom, min, max, mode);
        }
    }

    private int count(int from, int to) {
        try {
            return Integer.parseInt(text.substring(from, to));
        } catch (NumberFormatException e) {
            throw wrong("Illegal repetition", from);
        }
    }

    private Node repeat(final Node atom, final int min, final int max, final char mode) {
        if (atom instanceof Node.One) {
            return new Node.Run(runs++, ((Node.One) atom).chars, min, max, mode);
        }
        if (atom instanceof Node.Literal) {
            char c = ((Node.Literal) atom).first();
            return new Node.Run(runs++, new Chars.Ranges("" + c + c), min, max, mode);
        }
        final int slot = loops++;
        memory.loops = true;
        memory.parts |= mode == '+';
        memory.counted |= max == Node.MANY ? min > 1 : min > 0 || max > 1;
        Piece loop = new Piece() {
            Node link(Node after) {
                Node.Loop loop = new Node.Loop(slot, min, max, mode == '?');
                Row one = new Row();
                one.add(atom);
                loop.body = one.link(loop);
                loop.next = after;
                return new Node.Enter(loop);
            }
        };
        return mode == '+' ? new Node.Part(loop.link(new Node.PartEnd(false)), Node.Part.KEEP) : (Node) loop;
    }
}
