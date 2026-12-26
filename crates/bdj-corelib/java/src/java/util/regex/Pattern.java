package java.util.regex;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.Serializable;
import java.util.ArrayList;

/** Patterns see chars, not code points: one outside the first plane counts as two. */
public final class Pattern implements Serializable {
    private static final long serialVersionUID = 5073258162644648461L;

    public static final int UNIX_LINES = 1;
    public static final int CASE_INSENSITIVE = 2;
    public static final int COMMENTS = 4;
    public static final int MULTILINE = 8;
    public static final int LITERAL = 16;
    public static final int DOTALL = 32;
    public static final int UNICODE_CASE = 64;
    public static final int CANON_EQ = 128;

    private final String pattern;
    private final int flags;
    transient Node start;
    transient int groups;
    transient int loops;
    transient int runs;
    transient Node.Memory memory;

    private Pattern(String pattern, int flags) {
        this.pattern = pattern.toString();
        this.flags = flags;
        compile();
    }

    private void compile() {
        Compiler c = new Compiler(pattern, flags);
        start = c.compile();
        groups = c.groups;
        loops = c.loops;
        runs = c.runs;
        memory = c.memory;
    }

    private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
        in.defaultReadObject();
        compile();
    }

    public static Pattern compile(String regex) {
        return new Pattern(regex, 0);
    }

    public static Pattern compile(String regex, int flags) {
        return new Pattern(regex, flags);
    }

    public String pattern() {
        return pattern;
    }

    public String toString() {
        return pattern;
    }

    public int flags() {
        return flags;
    }

    public Matcher matcher(CharSequence input) {
        return new Matcher(this, input);
    }

    public static boolean matches(String regex, CharSequence input) {
        return compile(regex).matcher(input).matches();
    }

    public static String quote(String s) {
        StringBuffer out = new StringBuffer("\\Q");
        int from = 0;
        for (int end; (end = s.indexOf("\\E", from)) >= 0; from = end + 2) {
            out.append(s.substring(from, end)).append("\\E\\\\E\\Q");
        }
        return out.append(s.substring(from)).append("\\E").toString();
    }

    public String[] split(CharSequence input) {
        return split(input, 0);
    }

    public String[] split(CharSequence input, int limit) {
        String text = input.toString();
        ArrayList parts = new ArrayList();
        Matcher m = matcher(text);
        int from = 0;
        while ((limit <= 0 || parts.size() < limit - 1) && m.find()) {
            if (m.end() == 0) {
                // An empty match at the start splits nothing off.
                continue;
            }
            parts.add(text.substring(from, m.start()));
            from = m.end();
        }
        if (from == 0 && parts.isEmpty()) {
            return new String[] {text};
        }
        parts.add(text.substring(from));
        int count = parts.size();
        while (limit == 0 && count > 0 && ((String) parts.get(count - 1)).length() == 0) {
            count--;
        }
        return (String[]) parts.subList(0, count).toArray(new String[count]);
    }
}
