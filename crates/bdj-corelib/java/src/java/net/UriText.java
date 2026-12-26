package java.net;

/** Characters, escapes and quoting of RFC 2396, with Java's allowance for characters beyond ASCII. */
final class UriText {
    static final String UNRESERVED = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.!~*'()";
    static final String USER_INFO = UNRESERVED + ";:&=+$,";
    static final String AUTHORITY = USER_INFO + "@";
    static final String PATH = AUTHORITY + "/";
    static final String ANY = PATH + "?[]";

    private UriText() {}

    /** Whether Java lets {@code c}, which is not ASCII, stand for itself. */
    static boolean isOther(char c) {
        return c > 0x9f && !Character.isSpaceChar(c);
    }

    static boolean isHex(String s, int at) {
        return at < s.length() && Character.digit(s.charAt(at), 16) >= 0 && s.charAt(at) < 128;
    }

    /** Escapes what {@code legal} does not have, the percent sign included. */
    static String quote(String s, String legal) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c < 128 ? legal.indexOf(c) >= 0 : isOther(c)) {
                out.append(c);
            } else {
                escape(s.substring(i, i + 1), out);
            }
        }
        return out.toString();
    }

    static String ascii(String s) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < s.length();) {
            int from = i;
            while (i < s.length() && s.charAt(i) >= 128) {
                i++;
            }
            if (i > from) {
                escape(s.substring(from, i), out);
            } else {
                out.append(s.charAt(i++));
            }
        }
        return out.toString();
    }

    private static void escape(String s, StringBuffer out) {
        byte[] bytes = s.getBytes("UTF-8");
        for (int i = 0; i < bytes.length; i++) {
            out.append('%').append(Character.toUpperCase(Character.forDigit(bytes[i] >> 4 & 15, 16)))
                    .append(Character.toUpperCase(Character.forDigit(bytes[i] & 15, 16)));
        }
    }

    /** Replaces runs of escapes by the UTF-8 text they spell. */
    static String decode(String s) {
        if (s == null || s.indexOf('%') < 0) {
            return s;
        }
        StringBuffer out = new StringBuffer();
        byte[] run = new byte[s.length() / 3];
        for (int i = 0; i < s.length();) {
            int n = 0;
            while (i < s.length() && s.charAt(i) == '%') {
                if (!isHex(s, i + 1) || !isHex(s, i + 2)) {
                    throw new IllegalArgumentException("malformed escape in " + s);
                }
                run[n++] = (byte) Integer.parseInt(s.substring(i + 1, i + 3), 16);
                i += 3;
            }
            if (n > 0) {
                out.append(new String(run, 0, n, "UTF-8"));
            } else {
                out.append(s.charAt(i++));
            }
        }
        return out.toString();
    }
}
