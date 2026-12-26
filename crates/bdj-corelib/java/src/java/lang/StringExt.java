package java.lang;

import java.io.Serializable;
import java.util.Comparator;
import java.util.regex.Pattern;

final class StringExt {
    private StringExt() {}

    /** Copied into {@code String.CASE_INSENSITIVE_ORDER} when String initializes. */
    static final Comparator CASE_INSENSITIVE_ORDER = new CaseInsensitive();

    static void getBytes(String self, int from, int to, byte[] out, int at) {
        char[] chars = new char[Math.max(to - from, 0)];
        self.getChars(from, to, chars, 0);
        for (int i = 0; i < chars.length; i++) {
            out[at + i] = (byte) chars[i];
        }
    }

    static boolean matches(String self, String regex) {
        return Pattern.matches(regex, self);
    }

    static String replaceAll(String self, String regex, String replacement) {
        return Pattern.compile(regex).matcher(self).replaceAll(replacement);
    }

    static String replaceFirst(String self, String regex, String replacement) {
        return Pattern.compile(regex).matcher(self).replaceFirst(replacement);
    }

    static String[] split(String self, String regex) {
        return split(self, regex, 0);
    }

    static String[] split(String self, String regex, int limit) {
        return Pattern.compile(regex).split(self, limit);
    }

    private static class CaseInsensitive implements Comparator, Serializable {
        public int compare(Object a, Object b) {
            return ((String) a).compareToIgnoreCase((String) b);
        }
    }
}
