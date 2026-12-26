package java.text;

/** Words, numbers, runs of spaces and single symbols. */
final class WordBreaks extends CharacterBreaks {
    int next(String s, int from) {
        int at = lineEnd(s, from);
        if (at > from) {
            return at;
        }
        while (at < s.length() && (isSpace(s.charAt(at)) || s.charAt(at) == '\u00a0')) {
            at++;
        }
        if (at > from) {
            return lineEnd(s, at);
        }
        char c = s.charAt(from);
        int script = script(c);
        if (script != 0 && script != HANGUL) {
            while (at < s.length() && (script(s.charAt(at)) == script || isCombining(s.charAt(at)))) {
                at++;
            }
            return at;
        }
        boolean prefixed = "$\u00a2\u00a3\u00a4\u00a5\u20ac#.".indexOf(c) >= 0;
        int number = number(s, prefixed ? from + 1 : from);
        if (number > from + (prefixed ? 1 : 0)) {
            at = number;
            if (at < s.length() && "%\u2030".indexOf(s.charAt(at)) >= 0) {
                return at + 1;
            }
        } else if (!isWord(c) || isCombining(c)) {
            return character(s, from);
        }
        while (at < s.length() && (isWord(s.charAt(at)) || joins(s, at))) {
            at++;
        }
        return at;
    }

    private static boolean isWord(char c) {
        return isLetter(c) || isDigit(c) || script(c) == HANGUL;
    }

    /** Whether the punctuation at {@code at} is inside a word or number. */
    private static boolean joins(String s, int at) {
        if (at + 1 >= s.length()) {
            return false;
        }
        char c = s.charAt(at);
        char before = s.charAt(at - 1);
        char after = s.charAt(at + 1);
        if (isDigit(before) && isDigit(after)) {
            return ".,'".indexOf(c) >= 0;
        }
        return isWord(before) && !isDigit(before) && isWord(after) && !isDigit(after)
                && ".'-\u2010\u2011\u2012\u2013\u2014\u00b7".indexOf(c) >= 0;
    }
}
