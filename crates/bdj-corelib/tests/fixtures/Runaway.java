package fix;

import java.util.regex.Pattern;

/** Patterns that would take a JDK for ever. */
public class Runaway {
    static String bounded() {
        final String text = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!";
        String[] patterns = {"(a+)+$", "(a|aa)+$", "(a|a?)+$", "(?:(?:a+)+)+$", "(a+)+\\1b", "(?:(?=(a+))a)+b", "(a*){20}b"};
        String out = "";
        for (int i = 0; i < patterns.length; i++) {
            final Pattern p = Pattern.compile(patterns[i]);
            out += Fix.thrown(new Fix.Step() {
                public Object run() {
                    return Boolean.valueOf(p.matcher(text).find());
                }
            }) + " ";
        }
        return out;
    }
}
