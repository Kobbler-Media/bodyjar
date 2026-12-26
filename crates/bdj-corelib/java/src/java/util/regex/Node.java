package java.util.regex;

/**
 * A step of a compiled pattern. The matcher goes from step to step in a loop, for a call within a call for each
 * would soon be too deep. A step that has other ways to go, or something to undo, leaves a frame with the matcher.
 */
abstract class Node {
    Node next;

    /** What the last step of all leads to. */
    static final Node DONE = new End();

    /** Go on from {@code m.at}: the step after this one, or null if this fails. */
    abstract Node step(Matcher m);

    /** What followed has failed, so take up the frame left earlier: the step to go on with, or null. */
    Node retry(Matcher m, int a, int b, int c, int d) {
        throw new IllegalStateException();
    }

    /** Whether a frame only restores what was before. */
    boolean undoes(int a) {
        return false;
    }

    static final int MANY = Integer.MAX_VALUE;

    /** The most characters from here to the end of a lookbehind, {@code MANY} if there is no limit. */
    abstract int longest();

    static int sum(int a, int b) {
        return a == MANY || b == MANY || a > MANY - b ? MANY : a + b;
    }

    /** Which steps depend on nothing but where they start, so that what failed once fails again. */
    static final class Memory {
        /** Whether anything refers back to a group. */
        boolean back;
        /** Whether the end asked for changes on the way. */
        boolean behind;
        boolean parts;
        boolean loops;
        /** Whether a loop counts beyond one, so that its rounds differ. */
        boolean counted;

        boolean ofRuns() {
            return !back && !behind && (!loops || ofLoops());
        }

        boolean ofLoops() {
            return !back && !parts && !counted;
        }
    }

    /** The last of all. */
    static final class End extends Node {
        int longest() {
            return 0;
        }

        Node step(Matcher m) {
            if (m.whole && m.at != m.to) {
                return null;
            }
            m.groups[1] = m.at;
            return DONE;
        }
    }

    /** The end of a part matched on its own: a lookaround or a possessive group. */
    static final class PartEnd extends Node {
        private final boolean behind;

        PartEnd(boolean behind) {
            this.behind = behind;
        }

        int longest() {
            return 0;
        }

        Node step(Matcher m) {
            m.partEnd = m.at;
            return !behind || m.at == m.behindTo ? DONE : null;
        }
    }

    static final class One extends Node {
        final Chars chars;

        One(Chars chars) {
            this.chars = chars;
        }

        int longest() {
            return sum(1, next.longest());
        }

        Node step(Matcher m) {
            if (m.at >= m.to) {
                m.hitEnd = true;
                return null;
            }
            return chars.has(m.text.charAt(m.at++)) ? next : null;
        }
    }

    static final class Literal extends Node {
        private final String text;

        Literal(String text) {
            this.text = text;
        }

        char first() {
            return text.charAt(0);
        }

        int longest() {
            return sum(text.length(), next.longest());
        }

        Node step(Matcher m) {
            int length = text.length();
            for (int k = 0; k < length; k++) {
                if (m.at >= m.to) {
                    m.hitEnd = true;
                    return null;
                }
                if (m.text.charAt(m.at++) != text.charAt(k)) {
                    return null;
                }
            }
            return next;
        }
    }

    /** A set repeated, which needs a single frame. */
    static final class Run extends Node {
        private final int slot;
        private final Chars chars;
        private final int min;
        final int max;
        private final char mode;

        Run(int slot, Chars chars, int min, int max, char mode) {
            this.slot = slot;
            this.chars = chars;
            this.min = min;
            this.max = max;
            this.mode = mode;
        }

        int longest() {
            return max == MANY ? MANY : sum(max, next.longest());
        }

        private boolean fits(Matcher m, int i) {
            if (i >= m.to) {
                m.hitEnd = true;
                return false;
            }
            return chars.has(m.text.charAt(i));
        }

        /**
         * A run without a limit that failed from one place fails from every other within it, for it only offers
         * what follows fewer of the same places. So the matcher keeps one stretch of failures for each run.
         */
        private boolean remembers(Matcher m) {
            return max == MANY && m.runs != null;
        }

        Node step(Matcher m) {
            int i = m.at;
            int most = max;
            int to = -1;
            if (remembers(m)) {
                int from = m.runs[2 * slot];
                to = m.runs[2 * slot + 1];
                if (i >= from && i <= to) {
                    return null;
                }
                // Short of the places the stretch has tried; a possessive run has tried only the end, if that far.
                most = i >= from ? MANY : mode != '+' ? from + min - 1 - i : to - from >= min ? from - i : MANY;
            }
            int n = 0;
            int first = mode == '?' ? Math.min(min, most) : most;
            while (n < first && fits(m, i + n)) {
                n++;
            }
            m.work(n + 1);
            int end = most != MANY && n == most ? to : i + n;
            if (n < min || mode == '+' && max == MANY && n == most) {
                return failed(m, i, end);
            }
            if (mode == '?') {
                m.push(this, i, n, most, to);
            } else if (mode != '+' && n > min || remembers(m)) {
                m.push(this, i, mode == '+' ? min : n, end, 0);
            }
            m.at = i + n;
            return next;
        }

        private Node failed(Matcher m, int i, int end) {
            if (remembers(m)) {
                m.runs[2 * slot] = i;
                m.runs[2 * slot + 1] = end;
            }
            return null;
        }

        /** {@code n} characters from {@code i} were not right: one more if lazy, else one less. */
        Node retry(Matcher m, int i, int n, int limit, int to) {
            if (mode == '?') {
                if (n >= limit || !fits(m, i + n)) {
                    return failed(m, i, limit != MANY && n == limit ? to : i + n);
                }
                m.work(1);
                m.push(this, i, ++n, limit, to);
            } else {
                if (--n < min) {
                    return failed(m, i, limit);
                }
                if (n > min || remembers(m)) {
                    m.push(this, i, n, limit, 0);
                }
            }
            m.at = i + n;
            return next;
        }
    }

    static final class Choice extends Node {
        final Node[] ways;

        Choice(Node[] ways) {
            this.ways = ways;
        }

        int longest() {
            int most = 0;
            for (int k = 0; k < ways.length; k++) {
                most = Math.max(most, ways[k].longest());
            }
            return most;
        }

        Node step(Matcher m) {
            return way(m, m.at, 0);
        }

        private Node way(Matcher m, int i, int k) {
            if (k + 1 < ways.length) {
                m.push(this, i, k + 1, 0, 0);
            }
            m.at = i;
            return ways[k];
        }

        Node retry(Matcher m, int i, int k, int c, int d) {
            return way(m, i, k);
        }
    }

    /** Where a group begins or ends: a slot of the matcher's groups. */
    static final class Mark extends Node {
        private final int slot;

        Mark(int slot) {
            this.slot = slot;
        }

        int longest() {
            return next.longest();
        }

        Node step(Matcher m) {
            if ((slot & 1) == 0) {
                m.push(this, m.starts[slot / 2], 0, 0, 0);
                m.starts[slot / 2] = m.at;
            } else {
                m.push(this, m.groups[slot - 1], m.groups[slot], 0, 0);
                m.groups[slot - 1] = m.starts[slot / 2];
                m.groups[slot] = m.at;
            }
            return next;
        }

        boolean undoes(int a) {
            return true;
        }

        Node retry(Matcher m, int start, int end, int c, int d) {
            if ((slot & 1) == 0) {
                m.starts[slot / 2] = start;
            } else {
                m.groups[slot - 1] = start;
                m.groups[slot] = end;
            }
            return null;
        }
    }

    /** A group repeated: its body ends here, and {@code next} follows the last round. */
    static final class Loop extends Node {
        /** What a frame is for: the round before, the other way to go, or to remember that both failed. */
        private static final int UNDO = 0;
        private static final int OTHER = 1;
        private static final int FAILED = 2;

        Node body;
        private final int slot;
        private final int min;
        private final int max;
        private final boolean lazy;
        private boolean measured;

        Loop(int slot, int min, int max, boolean lazy) {
            this.slot = slot;
            this.min = min;
            this.max = max;
            this.lazy = lazy;
        }

        /** The body leads back here, where one round of it ends. */
        int longest() {
            if (measured) {
                return 0;
            }
            measured = true;
            int round = body.longest();
            measured = false;
            return round > 0 && max > (MANY - 1) / round ? MANY : sum(round * max, next.longest());
        }

        Node enter(Matcher m) {
            round(m, 0, -1);
            return step(m);
        }

        private void round(Matcher m, int count, int began) {
            m.push(this, UNDO, m.counts[slot], m.began[slot], 0);
            m.counts[slot] = count;
            m.began[slot] = began;
        }

        private Node again(Matcher m) {
            round(m, m.counts[slot] + 1, m.at);
            return body;
        }

        Node step(Matcher m) {
            int count = m.counts[slot];
            m.work(1);
            if (count < min) {
                return again(m);
            }
            if (m.failedBefore(slot, m.at)) {
                return null;
            }
            // A round that took nothing would go on for ever.
            if (count >= max || m.at == m.began[slot]) {
                return next;
            }
            m.push(this, OTHER, m.at, 0, 0);
            return lazy ? next : again(m);
        }

        boolean undoes(int what) {
            return what == UNDO;
        }

        Node retry(Matcher m, int what, int b, int c, int d) {
            if (what == UNDO) {
                m.counts[slot] = b;
                m.began[slot] = c;
                return null;
            }
            if (what == FAILED) {
                m.failed(slot, b);
                return null;
            }
            m.push(this, FAILED, b, 0, 0);
            m.at = b;
            return lazy ? again(m) : next;
        }
    }

    static final class Enter extends Node {
        private final Loop loop;

        Enter(Loop loop) {
            this.loop = loop;
        }

        int longest() {
            return loop.longest();
        }

        Node step(Matcher m) {
            return loop.enter(m);
        }
    }

    /** Matched once and not reconsidered: {@code (?>X)} and the lookarounds. */
    static final class Part extends Node {
        static final int KEEP = 0;
        static final int AHEAD = 1;
        static final int NOT_AHEAD = 2;
        static final int BEHIND = 3;
        static final int NOT_BEHIND = 4;

        private final Node body;
        private final int kind;
        /** How far back a lookbehind can start. */
        private final int farthest;

        Part(Node body, int kind) {
            this.body = body;
            this.kind = kind;
            farthest = kind >= BEHIND ? body.longest() : 0;
        }

        int longest() {
            return kind == KEEP ? sum(body.longest(), next.longest()) : next.longest();
        }

        private boolean behind(Matcher m, int i) {
            for (int start = i; start >= Math.max(m.from, i - farthest); start--) {
                m.work(1);
                int to = m.behindTo;
                m.behindTo = i;
                boolean found = m.run(body, start);
                m.behindTo = to;
                if (found) {
                    return true;
                }
            }
            return false;
        }

        Node step(Matcher m) {
            int i = m.at;
            int frames = m.frames;
            boolean found = kind >= BEHIND ? behind(m, i) : m.run(body, i);
            boolean wanted = kind != NOT_AHEAD && kind != NOT_BEHIND;
            if (found) {
                m.settle(frames, wanted);
            }
            m.at = kind == KEEP ? m.partEnd : i;
            return found == wanted ? next : null;
        }
    }

    static final class Back extends Node {
        private final int group;
        private final boolean anyCase;

        Back(int group, boolean anyCase) {
            this.group = group;
            this.anyCase = anyCase;
        }

        int longest() {
            return MANY;
        }

        Node step(Matcher m) {
            int start = m.groups[group * 2];
            if (start < 0) {
                return null;
            }
            int end = m.groups[group * 2 + 1];
            for (int k = start; k < end; k++) {
                if (m.at >= m.to) {
                    m.hitEnd = true;
                    return null;
                }
                char a = m.text.charAt(k);
                char b = m.text.charAt(m.at++);
                if (a != b && !(anyCase && Character.toLowerCase(a) == Character.toLowerCase(b))) {
                    return null;
                }
            }
            return next;
        }
    }

    /** A place between characters. */
    static final class At extends Node {
        private final char what;
        private final boolean unixLines;

        /** {@code ^} and {@code $} here are of lines; of the whole text they are {@code A} and {@code Z}. */
        At(char what, boolean unixLines) {
            this.what = what;
            this.unixLines = unixLines;
        }

        private boolean ends(char c) {
            return c == '\n' || !unixLines && (c == '\r' || c == '\u0085' || c == '\u2028' || c == '\u2029');
        }

        private static boolean word(Matcher m, int i) {
            if (i < m.from || i >= m.to) {
                return false;
            }
            char c = m.text.charAt(i);
            return c == '_' || Character.isLetterOrDigit(c);
        }

        /** Whether a line ends at {@code i}, which is not within a "\r\n". */
        private boolean lineEnd(Matcher m, int i) {
            return ends(m.text.charAt(i))
                    && !(!unixLines && m.text.charAt(i) == '\n' && i > m.from && m.text.charAt(i - 1) == '\r');
        }

        private boolean here(Matcher m, int i) {
            switch (what) {
                case 'A':
                    return i == m.from;
                case 'z':
                    return i == m.to;
                case 'G':
                    return i == m.previousEnd;
                case 'b':
                    return word(m, i - 1) != word(m, i);
                case 'B':
                    return word(m, i - 1) == word(m, i);
                case 'Z':
                    return i == m.to || lineEnd(m, i) && (i == m.to - 1
                            || i == m.to - 2 && !unixLines && m.text.charAt(i) == '\r' && m.text.charAt(i + 1) == '\n');
                case '$':
                    return i == m.to || lineEnd(m, i);
                default:
                    if (i == m.from) {
                        return true;
                    }
                    char before = m.text.charAt(i - 1);
                    return i < m.to && ends(before)
                            && !(before == '\r' && !unixLines && m.text.charAt(i) == '\n');
            }
        }

        int longest() {
            return next.longest();
        }

        Node step(Matcher m) {
            if (m.at >= m.to) {
                m.hitEnd = true;
            }
            return here(m, m.at) ? next : null;
        }
    }
}
