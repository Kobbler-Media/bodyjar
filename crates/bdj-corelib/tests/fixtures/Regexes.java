package fix;

import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

/** java.util.regex and the String members over it. */
public class Regexes {
    /** Every match of the pattern, with its groups. */
    private static String finds(String regex, int flags, String text) {
        StringBuffer out = new StringBuffer(regex).append('=');
        try {
            Matcher m = Pattern.compile(regex, flags).matcher(text);
            while (m.find()) {
                out.append('<').append(m.start());
                for (int i = 0; i <= m.groupCount(); i++) {
                    out.append(',').append(m.group(i));
                }
                out.append('>');
            }
            out.append(m.matches()).append(m.lookingAt());
        } catch (PatternSyntaxException e) {
            out.append("bad");
        }
        return out.append(' ').toString();
    }

    private static String each(String[] patterns, int flags, String text) {
        String out = "";
        for (int i = 0; i < patterns.length; i++) {
            out += finds(patterns[i], flags, text);
        }
        return out;
    }

    static String basics() {
        return each(new String[] {"a", "", ".", "ab?c", "a*", "a+?", "a??b", "(a)(b)?", "(a|ab)(c|bcd)(d*)", "x*", "^a", "d$", "a{2}",
            "a{1,}", "a{0,1}b", "[^ab]+", "[a-c&&[^b]]", "[ab[cd]]+", "\\w+", "\\W", "\\bb", "\\Ba", "(?:ab)+", "((a)|b)+",
            "(a+)+$", "(a*)*", "(a*)+", "(?:a|b)*?c", "[]a]", "[a-]", "\\.", "\\x61", "\\u0062", "\\0141", "\\Qa+\\E", "."},
                0, "aabcd abc a+b aaab");
    }

    static String quantifiers() {
        return each(new String[] {"a++b", "a*+a", "(?:ab)*+a", "(?>a+)b", "(?>a+)a", "(ab){2}", "(ab){1,2}?", "(a|b){3}c", "((a)b?)*",
            "(?:a?){3}b", "a{2,1}", "(a", "a)", "*a", "[a", "a{x}", "\\", "(?z)", "[b-a]"}, 0, "ababab aaab aabbc");
    }

    static String lookarounds() {
        return each(new String[] {"a(?=b)", "a(?!b)", "(?<=a)b", "(?<!a)b", "(?<=(a|ab))c", "(\\w)\\1", "(a)(?=(b))", "(?=(a+))a",
            "\\Gab?", "(?<=^|,)\\w*"}, 0, "abc aab acb,bb");
    }

    static String flags() {
        String text = "One\ntwo\r\nTHREE\n";
        return each(new String[] {"^\\w+$", "o.t", "one", "(?i)one", "(?i:O)NE", "t(?i)HREE", "\\Z", "\\z", "$", "\\A\\w"}, 0, text)
                + each(new String[] {"^\\w+$", "$", "^"}, Pattern.MULTILINE, text) + finds(".+", Pattern.DOTALL, text)
                + finds("(?m)^t.*", Pattern.UNIX_LINES, text) + finds("[a-f]+|\u00c9", Pattern.CASE_INSENSITIVE, "ABZe\u00e9")
                + finds("\u00c9", Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE, "\u00e9")
                + finds("a b # rest\n c", Pattern.COMMENTS, "abc") + finds("a.b", Pattern.LITERAL, "a.b axb");
    }

    static String classes() {
        String text = "aB1 _\u00e9\t-\u20ac";
        return each(new String[] {"\\p{Lower}", "\\p{Upper}", "\\P{Alpha}", "\\p{L}+", "\\pN", "\\p{Sc}", "\\p{Punct}", "\\p{Nope}",
            "[\\p{L}&&[^a]]+", "[\\w-]+", "[^\\s\\d]+", "[\\D]+", "\\S+", "\\p{Lu}", "\\p{Blank}"}, 0, text);
    }

    static String replacing() {
        Matcher m = Pattern.compile("(\\d)(\\d)?").matcher("a12b3");
        StringBuffer out = new StringBuffer();
        while (m.find()) {
            m.appendReplacement(out, "<$2\\$$1>");
        }
        m.appendTail(out);
        return out + "a.b.c".replaceAll(".", "x") + "a.b.c".replaceAll("\\.", "-") + "aaa".replaceFirst("a", "b") + "abc".replaceAll("", "-")
                + "abc".matches("[a-c]+") + "abc".matches("ab") + Pattern.quote("a\\Eb") + Matcher.quoteReplacement("$1\\")
                + "x1y".replaceAll("(\\d)", "$12") + Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return "a".replaceAll("a", "$1");
                    }
                }) + Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return Pattern.compile("a").matcher("b").group();
                    }
                });
    }

    static String splitting() {
        String[][] cases = {{"a,b,,c,,", ","}, {"boo:and:foo", "o"}, {"", ","}, {",a", ","}, {"abc", ""}, {" a  b ", " +"}, {"abc", "x"},
            {",,", ","}, {"a1b22c", "\\d+"}};
        int[] limits = {0, 2, -1};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < cases.length; i++) {
            for (int k = 0; k < limits.length; k++) {
                String[] parts = cases[i][0].split(cases[i][1], limits[k]);
                out.append(parts.length);
                for (int n = 0; n < parts.length; n++) {
                    out.append('[').append(parts[n]).append(']');
                }
                out.append(' ');
            }
        }
        return out.toString();
    }

    /** Long failures that retrying at every place would make quadratic, or worse. */
    static String slowPatterns() {
        char[] all = new char[20000];
        java.util.Arrays.fill(all, 'w');
        String words = new String(all);
        java.util.Arrays.fill(all, ' ');
        String spaces = new String(all) + ".";
        String[] patterns = {".*x", ".*?x", ".*+x", "\\w+@", "(\\w+)@", "((\\w*))[0-9]", "\\w{3,}@", "(?:\\w+)-"};
        String out = "";
        for (int i = 0; i < patterns.length; i++) {
            out += Pattern.compile(patterns[i]).matcher(words).find() + "" + Pattern.compile(patterns[i]).matcher(words + "@x1-\n@").find();
        }
        out += Pattern.compile("\\s+$").matcher(spaces).find() + spaces.trim().replaceAll("\\s+$", "");
        String few = "aaaaaaaaaaaaaaaaaaaa!";
        String[] nested = {"(a+)+$", "(a|aa)+$", "(a*)*$", "(?:a|a)+$", "(a+)+b|a!", "([a-z]+)*=", "(.*)*x", "(a?b?)*c", "a*a*a*a*b"};
        for (int i = 0; i < nested.length; i++) {
            out += finds(nested[i], 0, few) + finds(nested[i], 0, "aab aaac");
        }
        return out;
    }

    /** Many rounds of groups, each a call within a call in a JDK. */
    static String manyRounds() {
        StringBuffer b = new StringBuffer();
        for (int i = 0; i < 1000; i++) {
            b.append("ab,");
        }
        String[] patterns = {"(a|b|,)*", "(?:(\\w+),)+", "((a)(b)?,)*?$", "(?>(\\w|,)+)", "(?=(?:\\w\\w,)+$)a", "(a|b|,)*x"};
        String out = "";
        for (int i = 0; i < patterns.length; i++) {
            out += finds(patterns[i], 0, b.toString()).hashCode() + " ";
        }
        return out + b.toString().split("(,|;)").length;
    }

    static String longInput() {
        StringBuffer b = new StringBuffer();
        for (int i = 0; i < 20000; i++) {
            b.append(i % 7 == 0 ? ' ' : 'w');
        }
        return b.toString().split(" ").length + "" + Pattern.compile(".*x").matcher(b.substring(0, 500)).find()
                + b.toString().replaceAll("w+", "").length() + new PatternSyntaxException("why", "a(b", 1).getMessage();
    }

    static String regions() {
        Matcher m = Pattern.compile("^b.").matcher("abcbd");
        m.region(1, 4);
        String out = "" + m.find() + m.start() + m.regionStart() + m.regionEnd() + m.find();
        m.reset("bz");
        out += m.lookingAt() + m.group() + m.end() + m.find(0);
        return out + m.toMatchResult().group() + m.usePattern(Pattern.compile("z")).find(1) + m.pattern() + m.pattern().flags();
    }
}
