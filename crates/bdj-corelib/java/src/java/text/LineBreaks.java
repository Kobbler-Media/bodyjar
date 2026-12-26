package java.text;

/** Where a line may be broken: after spaces and dashes, and around characters written without spaces. */
final class LineBreaks extends CharacterBreaks {
    private static final String OPENING = "([{\u00ab\u2018\u201c\u201a\u201e\u3008\u300a\u300c\u300e\u3010\u3014\uff08\uff3b\uff5b\uff62";
    private static final String CURRENCY = "\u00a2\u00a3\u00a4\u00a5\u20ac";
    /** What stays on the line of the text before it. */
    private static final String CLOSING = ".,:;!?%)]}\"'$-\u00ad\u00bb\u2010\u2012\u2013\u2014\u2019\u201d\u2030\u3001\u3002\u3009"
            + "\u300b\u300d\u300f\u3011\u3015\u3041\u3043\u3045\u3047\u3049\u3063\u3083\u3085\u3087\u308e\u309b\u309c\u309d\u309e"
            + "\u30a1\u30a3\u30a5\u30a7\u30a9\u30c3\u30e3\u30e5\u30e7\u30ee\u30f5\u30f6\u30fb\u30fc\u30fd\u30fe"
            + "\uff01\uff05\uff09\uff0c\uff0e\uff1a\uff1b\uff1f\uff3d\uff5d\uff61\uff63\uff64";

    private static boolean in(String kind, String s, int at) {
        return at < s.length() && kind.indexOf(s.charAt(at)) >= 0;
    }

    int next(String s, int from) {
        int at = body(s, from);
        while (in(CLOSING, s, at) || at > from && at < s.length() && isCombining(s.charAt(at))) {
            at++;
        }
        while (at < s.length() && isSpace(s.charAt(at)) && s.charAt(at) != '\t') {
            at++;
        }
        return in("\t", s, at) ? at + 1 : Math.max(lineEnd(s, at), at);
    }

    /** The end of what may not be broken, before any closing punctuation. */
    private static int body(String s, int from) {
        int at = from;
        while (in(OPENING, s, at) || in(CURRENCY, s, at) || in("\"'$", s, at)
                || in("-.", s, at) && at + 1 < s.length() && isDigit(s.charAt(at + 1))) {
            at++;
        }
        if (at == s.length() || isSpace(s.charAt(at)) || lineEnd(s, at) > at) {
            return at;
        }
        if (isIdeographic(s.charAt(at))) {
            return character(s, at);
        }
        int number = number(s, at);
        for (int i = at; i < number; i++) {
            if (!isDigit(s.charAt(i))) {
                return number;
            }
        }
        while (at < s.length() && !endsBody(s, at, from)) {
            at++;
        }
        return at;
    }

    private static boolean isIdeographic(char c) {
        return script(c) != 0 && !(c >= 0xff66 && c <= 0xff9f);
    }

    private static boolean endsBody(String s, int at, int from) {
        char c = s.charAt(at);
        if (c == '\'' && at > from && at + 1 < s.length()) {
            return !isLetter(s.charAt(at - 1)) && !isDigit(s.charAt(at - 1))
                    || !isLetter(s.charAt(at + 1)) && !isDigit(s.charAt(at + 1));
        }
        return isSpace(c) || in(CLOSING, s, at) || in(OPENING, s, at) || in(CURRENCY, s, at) || isIdeographic(c)
                || lineEnd(s, at) > at;
    }
}
