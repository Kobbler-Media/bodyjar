package java.net;

import java.io.UnsupportedEncodingException;

/** Writes text as application/x-www-form-urlencoded. */
public class URLEncoder {
    private static final String KEPT = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.*";

    private URLEncoder() {}

    public static String encode(String s) {
        try {
            return encode(s, "UTF-8");
        } catch (UnsupportedEncodingException e) {
            throw new IllegalStateException(e.toString());
        }
    }

    public static String encode(String s, String enc) throws UnsupportedEncodingException {
        "".getBytes(enc);
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < s.length();) {
            char c = s.charAt(i);
            if (KEPT.indexOf(c) >= 0 || c == ' ') {
                out.append(c == ' ' ? '+' : c);
                i++;
                continue;
            }
            // A whole run, so that surrogate pairs stay together.
            int from = i;
            while (i < s.length() && KEPT.indexOf(s.charAt(i)) < 0 && s.charAt(i) != ' ') {
                i++;
            }
            byte[] bytes = s.substring(from, i).getBytes(enc);
            for (int j = 0; j < bytes.length; j++) {
                out.append('%').append(Character.toUpperCase(Character.forDigit(bytes[j] >> 4 & 15, 16)))
                        .append(Character.toUpperCase(Character.forDigit(bytes[j] & 15, 16)));
            }
        }
        return out.toString();
    }
}
