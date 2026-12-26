package java.net;

import java.io.UnsupportedEncodingException;

/** Reads application/x-www-form-urlencoded text. */
public class URLDecoder {
    public static String decode(String s) {
        try {
            return decode(s, "UTF-8");
        } catch (UnsupportedEncodingException e) {
            throw new IllegalStateException(e.toString());
        }
    }

    public static String decode(String s, String enc) throws UnsupportedEncodingException {
        if (enc.length() == 0) {
            throw new UnsupportedEncodingException("URLDecoder: empty string enc parameter");
        }
        StringBuffer out = new StringBuffer();
        byte[] run = new byte[s.length() / 3];
        for (int i = 0; i < s.length();) {
            int n = 0;
            while (i < s.length() && s.charAt(i) == '%') {
                if (!UriText.isHex(s, i + 1) || !UriText.isHex(s, i + 2)) {
                    throw new IllegalArgumentException("URLDecoder: Illegal hex characters in escape (%) pattern");
                }
                run[n++] = (byte) Integer.parseInt(s.substring(i + 1, i + 3), 16);
                i += 3;
            }
            if (n > 0) {
                out.append(new String(run, 0, n, enc));
            } else {
                out.append(s.charAt(i) == '+' ? ' ' : s.charAt(i));
                i++;
            }
        }
        return out.toString();
    }
}
