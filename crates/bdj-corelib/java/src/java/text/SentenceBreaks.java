package java.text;

/** Ends a sentence after its closing punctuation and the spaces that follow. */
final class SentenceBreaks extends CharacterBreaks {
    private static final String CLOSING = "\"')]}\u00bb\u2019\u201d\u3009\u300b\u300d\u300f\u3011\u3015\uff09\uff3d\uff5d";

    int next(String s, int from) {
        for (int at = from; at < s.length(); at++) {
            char c = s.charAt(at);
            if (c == '\u2029') {
                return at + 1;
            }
            if (c == '.' || isFinal(c)) {
                int end = end(s, at);
                if (end > 0) {
                    return end;
                }
            }
        }
        return s.length();
    }

    private static boolean isFinal(char c) {
        return "?!\u3002\uff01\uff0e\uff1f".indexOf(c) >= 0;
    }

    /** The end of the sentence whose punctuation starts at {@code at}, or 0 if it goes on. */
    private static int end(String s, int at) {
        boolean certain = false;
        while (at < s.length() && (s.charAt(at) == '.' || isFinal(s.charAt(at)))) {
            certain |= s.charAt(at++) != '.';
        }
        int marks = at;
        while (at < s.length() && CLOSING.indexOf(s.charAt(at)) >= 0) {
            at++;
        }
        while (at < s.length() && s.charAt(at) != '\u2029' && (isSpace(s.charAt(at)) || lineEnd(s, at) > at)) {
            certain |= lineEnd(s, at) > at;
            at++;
        }
        if (at < s.length() && s.charAt(at) == '\u2029') {
            return at + 1;
        }
        // A period also ends abbreviations, so what follows has to look like a sentence.
        return certain || at == s.length() || at > marks && starts(s.charAt(at)) ? at : 0;
    }

    private static boolean starts(char c) {
        return "\"'([{\u3008\u300a\u300c\u300e\u3010\u3014\uff08".indexOf(c) >= 0
                || script(c) != 0 || isLetter(c) && Character.toLowerCase(c) != c;
    }
}
