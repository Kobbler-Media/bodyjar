package javax.security.auth.x500;

import java.io.IOException;
import java.security.Der;
import java.util.Vector;

/** One relative distinguished name: usually one attribute, sometimes several joined by "+". */
final class Rdn {
    static final int READABLE = 0;
    static final int OLD_STYLE = 1;
    static final int PLAIN = 2;
    static final int CANONICAL = 3;

    private static final int PRINTABLE_STRING = 19;
    private static final int T61_STRING = 20;
    private static final int IA5_STRING = 22;
    private static final int BMP_STRING = 30;

    /** Keywords and identifiers: first those of RFC 1779, then those RFC 2253 adds, then those only a reader sees. */
    private static final String[] KEYWORDS = {
        "CN", "2.5.4.3", "C", "2.5.4.6", "L", "2.5.4.7", "ST", "2.5.4.8", "O", "2.5.4.10", "OU", "2.5.4.11",
        "STREET", "2.5.4.9", "DC", "0.9.2342.19200300.100.1.25", "UID", "0.9.2342.19200300.100.1.1",
        "T", "2.5.4.12", "S", "2.5.4.8", "IP", "1.3.6.1.4.1.42.2.11.2.1", "DNQ", "2.5.4.46", "DNQUALIFIER", "2.5.4.46",
        "SURNAME", "2.5.4.4", "GIVENNAME", "2.5.4.42", "INITIALS", "2.5.4.43", "GENERATION", "2.5.4.44",
        "EMAILADDRESS", "1.2.840.113549.1.9.1", "SERIALNUMBER", "2.5.4.5",
    };
    private static final int OLD_STYLE_COUNT = 7;
    private static final int PLAIN_COUNT = 9;

    private final String[] oids;
    /** Encoded attribute values. */
    private final byte[][] values;

    private Rdn(String[] oids, byte[][] values) {
        this.oids = oids;
        this.values = values;
    }

    static Rdn[] read(Der sequence) throws IOException {
        if (sequence.tag != Der.SEQUENCE) {
            throw new IOException("not a DER sequence");
        }
        Vector all = new Vector();
        while (sequence.more()) {
            Vector oids = new Vector();
            Vector values = new Vector();
            for (Der set = sequence.next(Der.SET); set.more();) {
                Der attribute = set.next(Der.SEQUENCE);
                oids.addElement(attribute.next(Der.OID).oid());
                values.addElement(attribute.next().encoded());
            }
            all.addElement(of(oids, values));
        }
        return (Rdn[]) all.toArray(new Rdn[all.size()]);
    }

    private static Rdn of(Vector oids, Vector values) {
        return new Rdn((String[]) oids.toArray(new String[oids.size()]), (byte[][]) values.toArray(new byte[values.size()][]));
    }

    byte[] encoded() {
        byte[][] attributes = new byte[oids.length][];
        for (int i = 0; i < attributes.length; i++) {
            attributes[i] = Der.encode(Der.SEQUENCE, new byte[][] {Der.encodeOid(oids[i]), values[i]});
        }
        return Der.encode(Der.SET, attributes);
    }

    /** Names are written most significant last, the reverse of how they are encoded. */
    static String join(Rdn[] names, int style) {
        StringBuffer out = new StringBuffer();
        for (int i = names.length - 1; i >= 0; i--) {
            for (int j = 0; j < names[i].oids.length; j++) {
                out.append(j == 0 ? "" : style >= PLAIN ? "+" : " + ");
                names[i].append(j, style, out);
            }
            out.append(i == 0 ? "" : style >= PLAIN ? "," : ", ");
        }
        return out.toString();
    }

    private void append(int i, int style, StringBuffer out) {
        String keyword = keyword(oids[i], style);
        String text = text(values[i]);
        if (style == CANONICAL) {
            int tag = values[i][0];
            text = tag == Der.UTF8_STRING || tag == PRINTABLE_STRING ? text : null;
            keyword = keyword == null ? null : keyword.toLowerCase();
            text = text == null ? null : squeezed(text).toLowerCase();
        }
        out.append(keyword != null ? keyword : style == PLAIN || style == CANONICAL ? oids[i] : "OID." + oids[i]).append('=');
        if (text == null || keyword == null && style >= PLAIN) {
            appendHex(values[i], out);
        } else if (style >= PLAIN) {
            appendEscaped(text, out);
        } else {
            appendQuoted(text, out);
        }
    }

    private static String keyword(String oid, int style) {
        int count = style == READABLE ? KEYWORDS.length / 2 : style == OLD_STYLE ? OLD_STYLE_COUNT : PLAIN_COUNT;
        for (int i = 0; i < count; i++) {
            if (KEYWORDS[2 * i + 1].equals(oid)) {
                return KEYWORDS[2 * i];
            }
        }
        return null;
    }

    /** Null for a value that is not a string. */
    private static String text(byte[] value) {
        try {
            Der der = Der.of(value);
            switch (der.tag) {
                case Der.UTF8_STRING:
                    return new String(der.contents(), "UTF-8");
                case PRINTABLE_STRING:
                case T61_STRING:
                case IA5_STRING:
                    return new String(der.contents(), "ISO-8859-1");
                case BMP_STRING:
                    return new String(der.contents(), "UTF-16BE");
                default:
                    return null;
            }
        } catch (IOException e) {
            return null;
        }
    }

    /** Without outer spaces, and with inner runs of them made one. */
    private static String squeezed(String text) {
        StringBuffer out = new StringBuffer();
        text = text.trim();
        for (int i = 0; i < text.length(); i++) {
            if (text.charAt(i) != ' ' || text.charAt(i - 1) != ' ') {
                out.append(text.charAt(i));
            }
        }
        return out.toString();
    }

    private static void appendHex(byte[] value, StringBuffer out) {
        out.append('#');
        for (int i = 0; i < value.length; i++) {
            out.append(Character.forDigit(value[i] >> 4 & 15, 16)).append(Character.forDigit(value[i] & 15, 16));
        }
    }

    private static void appendEscaped(String text, StringBuffer out) {
        int last = text.length() - 1;
        for (int i = 0; i <= last; i++) {
            char c = text.charAt(i);
            if (",+\"\\<>;=".indexOf(c) >= 0 || c == ' ' && (i == 0 || i == last) || c == '#' && i == 0) {
                out.append('\\');
            }
            out.append(c);
        }
    }

    private static void appendQuoted(String text, StringBuffer out) {
        boolean quoted = text.startsWith(" ") || text.endsWith(" ") || text.indexOf("  ") >= 0 || text.startsWith("#");
        for (int i = 0; i < text.length(); i++) {
            quoted |= ",+=\n<>;\\\"".indexOf(text.charAt(i)) >= 0;
        }
        if (!quoted) {
            out.append(text);
            return;
        }
        out.append('"');
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            out.append(c == '"' || c == '\\' ? "\\" : "").append(c);
        }
        out.append('"');
    }

    /** Reads what {@link #join} writes in any style. */
    static Rdn[] parse(String name) {
        Vector reversed = new Vector();
        int at = 0;
        while (at < name.length()) {
            Vector oids = new Vector();
            Vector values = new Vector();
            char separator;
            do {
                int equals = name.indexOf('=', at);
                if (equals < 0) {
                    throw new IllegalArgumentException("improperly specified input name: " + name);
                }
                String oid = oid(name.substring(at, equals).trim());
                StringBuffer value = new StringBuffer();
                at = value(name, equals + 1, value);
                oids.addElement(oid);
                values.addElement(encode(oid, value.toString()));
                separator = at < name.length() ? name.charAt(at) : ',';
                at++;
            } while (separator == '+');
            reversed.addElement(of(oids, values));
        }
        Rdn[] out = new Rdn[reversed.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = (Rdn) reversed.elementAt(out.length - 1 - i);
        }
        return out;
    }

    private static String oid(String keyword) {
        String upper = keyword.toUpperCase();
        for (int i = 0; i < KEYWORDS.length; i += 2) {
            if (KEYWORDS[i].equals(upper)) {
                return KEYWORDS[i + 1];
            }
        }
        String digits = upper.startsWith("OID.") ? upper.substring(4) : upper;
        if (digits.indexOf('.') < 1 || !Character.isDigit(digits.charAt(0))) {
            throw new IllegalArgumentException("improperly specified input name: unknown keyword " + keyword);
        }
        return digits;
    }

    /** Unescapes a value into {@code out} and returns the index of the separator after it. */
    private static int value(String name, int at, StringBuffer out) {
        while (at < name.length() && name.charAt(at) == ' ') {
            at++;
        }
        boolean quoted = false;
        int kept = 0;
        for (; at < name.length(); at++) {
            char c = name.charAt(at);
            if (c == '"') {
                quoted = !quoted;
                kept = out.length();
            } else if (c == '\\' && at + 1 < name.length()) {
                out.append(name.charAt(++at));
                kept = out.length();
            } else if (!quoted && (c == ',' || c == ';' || c == '+')) {
                break;
            } else {
                out.append(c);
                kept = c == ' ' ? kept : out.length();
            }
        }
        if (quoted) {
            throw new IllegalArgumentException("improperly specified input name: unterminated quote");
        }
        out.setLength(kept);
        return at;
    }

    private static byte[] encode(String oid, String value) {
        if (value.startsWith("#") && value.length() % 2 == 1) {
            byte[] raw = new byte[value.length() / 2];
            for (int i = 0; i < raw.length; i++) {
                raw[i] = (byte) Integer.parseInt(value.substring(2 * i + 1, 2 * i + 3), 16);
            }
            return raw;
        }
        boolean ascii = oid.equals("1.2.840.113549.1.9.1") || oid.equals("0.9.2342.19200300.100.1.25");
        boolean printable = !ascii;
        for (int i = 0; printable && i < value.length(); i++) {
            char c = value.charAt(i);
            printable = c < 128 && (Character.isLetterOrDigit(c) || " '()+,-./:=?".indexOf(c) >= 0);
        }
        return Der.encode(ascii ? IA5_STRING : printable ? PRINTABLE_STRING : Der.UTF8_STRING, value.getBytes("UTF-8"));
    }
}
