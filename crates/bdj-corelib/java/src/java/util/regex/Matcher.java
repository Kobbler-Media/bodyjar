package java.util.regex;

public final class Matcher implements MatchResult {
    /** Steps after which failures of loops are remembered. */
    private static final int LONG = 2000;
    /** Steps, beside some for each character, after which a search gives up: it would seem never to end. */
    private static final int ENDLESS = 3000000;

    /** The most frames at a time, a power of two; a JDK overflows its stack long before. */
    private static final int DEEPEST = 1 << 18;

    private Pattern pattern;
    private CharSequence input;
    String text;
    /** The region searched. */
    int from;
    int to;
    /** Start and end of each group, -1 if it did not match; group 0 is the whole match. */
    int[] groups;
    /** Where each group being matched began. */
    int[] starts;
    /** The rounds of each loop, and where its last began. */
    int[] counts;
    int[] began;
    /** Where the next step begins. */
    int at;
    /** What to go back to when a step fails, each with four numbers. */
    int frames;
    private Node[] owners = new Node[16];
    private int[] numbers = new int[64];
    int partEnd;
    int behindTo;
    /** Whether the match must take the whole region. */
    boolean whole;
    /** The stretch where each run fails, for the search in hand; null if failing depends on more than the place. */
    int[] runs;
    /** A bit for each loop and place where it fails, once the search takes long. */
    private int[] loops;
    private int steps;
    int previousEnd;
    boolean hitEnd;
    private boolean found;
    private int appended;

    Matcher(Pattern pattern, CharSequence input) {
        this.pattern = pattern;
        reset(input);
    }

    public Pattern pattern() {
        return pattern;
    }

    public Matcher usePattern(Pattern p) {
        if (p == null) {
            throw new IllegalArgumentException("Pattern cannot be null");
        }
        pattern = p;
        allocate();
        found = false;
        return this;
    }

    private void allocate() {
        groups = new int[pattern.groups * 2];
        starts = new int[pattern.groups];
        counts = new int[pattern.loops];
        began = new int[pattern.loops];
    }

    public Matcher reset(CharSequence input) {
        this.input = input;
        return reset();
    }

    public Matcher reset() {
        text = input.toString();
        from = 0;
        to = text.length();
        allocate();
        previousEnd = 0;
        appended = 0;
        found = false;
        return this;
    }

    public Matcher region(int start, int end) {
        if (start < 0 || start > end || end > input.length()) {
            throw new IndexOutOfBoundsException(start < 0 || start > input.length() ? "start" : end < 0
                    || end > input.length() ? "end" : "start > end");
        }
        reset();
        from = start;
        to = end;
        previousEnd = start;
        return this;
    }

    public int regionStart() {
        return from;
    }

    public int regionEnd() {
        return to;
    }

    public boolean hitEnd() {
        return hitEnd;
    }

    /** Leave a frame that brings {@code node} back, with these numbers, once what follows has failed. */
    void push(Node node, int a, int b, int c, int d) {
        if (frames == owners.length) {
            if (frames == DEEPEST) {
                throw new StackOverflowError("too many ways left to match " + pattern);
            }
            Node[] moreOwners = new Node[frames * 2];
            System.arraycopy(owners, 0, moreOwners, 0, frames);
            owners = moreOwners;
            int[] moreNumbers = new int[frames * 8];
            System.arraycopy(numbers, 0, moreNumbers, 0, frames * 4);
            numbers = moreNumbers;
        }
        int k = frames * 4;
        numbers[k] = a;
        numbers[k + 1] = b;
        numbers[k + 2] = c;
        numbers[k + 3] = d;
        owners[frames++] = node;
    }

    private Node pop() {
        int k = --frames * 4;
        return owners[frames].retry(this, numbers[k], numbers[k + 1], numbers[k + 2], numbers[k + 3]);
    }

    /** Whether the steps from {@code node} on match at {@code i}. If so their frames stay, else all is as before. */
    boolean run(Node node, int i) {
        int base = frames;
        at = i;
        while (node != Node.DONE) {
            if (node != null) {
                node = node.step(this);
            } else if (frames > base) {
                node = pop();
            } else {
                return false;
            }
        }
        return true;
    }

    /** Give up the other ways left since there were {@code base} frames, and undo what was done unless it is kept. */
    void settle(int base, boolean keep) {
        if (!keep) {
            while (frames > base) {
                if (owners[frames - 1].undoes(numbers[(frames - 1) * 4])) {
                    pop();
                } else {
                    frames--;
                }
            }
            return;
        }
        int kept = base;
        for (int i = base; i < frames; i++) {
            if (owners[i].undoes(numbers[i * 4])) {
                owners[kept] = owners[i];
                System.arraycopy(numbers, i * 4, numbers, kept * 4, 4);
                kept++;
            }
        }
        frames = kept;
    }

    private void begin(boolean whole) {
        this.whole = whole;
        hitEnd = false;
        steps = 0;
        loops = null;
        runs = null;
        if (pattern.memory.ofRuns()) {
            runs = new int[2 * pattern.runs];
            for (int i = 0; i < runs.length; i++) {
                runs[i] = -1 - (i & 1);
            }
        }
    }

    void work(int n) {
        steps += n;
        if (steps - ENDLESS > 20 * (to - from)) {
            throw new StackOverflowError("a match without end of " + pattern);
        }
    }

    private int bit(int loop, int at) {
        return loop * (to - from + 1) + at - from;
    }

    boolean failedBefore(int loop, int at) {
        return loops != null && (loops[bit(loop, at) >> 5] >> bit(loop, at) & 1) != 0;
    }

    void failed(int loop, int at) {
        if (loops == null) {
            long bits = (long) pattern.loops * (to - from + 1);
            if (steps < LONG || bits > Integer.MAX_VALUE || !pattern.memory.ofLoops()) {
                return;
            }
            loops = new int[(int) (bits >> 5) + 1];
        }
        loops[bit(loop, at) >> 5] |= 1 << bit(loop, at);
    }

    private boolean match(int at) {
        for (int i = 0; i < groups.length; i++) {
            groups[i] = -1;
        }
        frames = 0;
        found = run(pattern.start, at);
        groups[0] = at;
        if (found) {
            previousEnd = groups[1];
        }
        return found;
    }

    public boolean matches() {
        begin(true);
        return match(from);
    }

    public boolean lookingAt() {
        begin(false);
        return match(from);
    }

    public boolean find() {
        int at = previousEnd;
        if (found && groups[0] == groups[1]) {
            at++;
        }
        return search(Math.max(at, from));
    }

    public boolean find(int start) {
        if (start < 0 || start > input.length()) {
            throw new IndexOutOfBoundsException("Illegal start index");
        }
        reset();
        return search(start);
    }

    private boolean search(int start) {
        begin(false);
        for (int at = start; at <= to; at++) {
            if (match(at)) {
                return true;
            }
        }
        found = false;
        hitEnd = true;
        // Nothing more is found until a reset.
        previousEnd = to + 1;
        return false;
    }

    private void check() {
        if (!found) {
            throw new IllegalStateException("No match found");
        }
    }

    private int slot(int group) {
        if (group < 0 || group > groupCount()) {
            throw new IndexOutOfBoundsException("No group " + group);
        }
        return group * 2;
    }

    public int start() {
        check();
        return groups[0];
    }

    public int start(int group) {
        check();
        return groups[slot(group)];
    }

    public int end() {
        check();
        return groups[1];
    }

    public int end(int group) {
        check();
        return groups[slot(group) + 1];
    }

    public String group() {
        return group(0);
    }

    public String group(int group) {
        check();
        int slot = slot(group);
        return groups[slot] < 0 ? null : text.substring(groups[slot], groups[slot + 1]);
    }

    public int groupCount() {
        return pattern.groups - 1;
    }

    public MatchResult toMatchResult() {
        Matcher copy = new Matcher(pattern, text);
        System.arraycopy(groups, 0, copy.groups, 0, groups.length);
        copy.found = found;
        return copy;
    }

    public static String quoteReplacement(String s) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '\\' || c == '$') {
                out.append('\\');
            }
            out.append(c);
        }
        return out.toString();
    }

    public Matcher appendReplacement(StringBuffer out, String replacement) {
        check();
        StringBuffer with = new StringBuffer();
        for (int i = 0; i < replacement.length(); i++) {
            char c = replacement.charAt(i);
            if (c == '\\') {
                if (++i == replacement.length()) {
                    throw new IllegalArgumentException("character to be escaped is missing");
                }
                with.append(replacement.charAt(i));
            } else if (c == '$') {
                if (++i == replacement.length()) {
                    throw new IllegalArgumentException("Illegal group reference: group index is missing");
                }
                int group = replacement.charAt(i) - '0';
                if (group < 0 || group > 9) {
                    throw new IllegalArgumentException("Illegal group reference");
                }
                // More digits belong to it while there is such a group.
                while (i + 1 < replacement.length() && replacement.charAt(i + 1) >= '0' && replacement.charAt(i + 1) <= '9'
                        && group * 10 + replacement.charAt(i + 1) - '0' <= groupCount()) {
                    group = group * 10 + replacement.charAt(++i) - '0';
                }
                String text = group(group);
                with.append(text == null ? "" : text);
            } else {
                with.append(c);
            }
        }
        out.append(text.substring(appended, groups[0])).append(with);
        appended = groups[1];
        return this;
    }

    public StringBuffer appendTail(StringBuffer out) {
        return out.append(text.substring(appended));
    }

    public String replaceAll(String replacement) {
        return replace(replacement, Integer.MAX_VALUE);
    }

    public String replaceFirst(String replacement) {
        return replace(replacement, 1);
    }

    private String replace(String replacement, int times) {
        if (replacement == null) {
            throw new NullPointerException("replacement");
        }
        reset();
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < times && find(); i++) {
            appendReplacement(out, replacement);
        }
        return appendTail(out).toString();
    }
}
