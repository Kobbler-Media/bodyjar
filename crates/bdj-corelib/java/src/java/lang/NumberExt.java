package java.lang;

/** What the whole-number wrappers forward here. */
final class NumberExt {
    private NumberExt() {}

    private static long decode(String text, long min, long max) {
        int start = 0;
        int radix = 10;
        if (text.length() == 0) {
            throw new NumberFormatException("Zero length string");
        }
        boolean negative = text.charAt(0) == '-';
        if (negative || text.charAt(0) == '+') {
            start++;
        }
        if (text.startsWith("0x", start) || text.startsWith("0X", start)) {
            start += 2;
            radix = 16;
        } else if (text.startsWith("#", start)) {
            start++;
            radix = 16;
        } else if (text.startsWith("0", start) && text.length() > start + 1) {
            start++;
            radix = 8;
        }
        if (text.startsWith("-", start) || text.startsWith("+", start)) {
            throw new NumberFormatException("Sign character in wrong position");
        }
        String digits = text.substring(start);
        long value = Long.parseLong(negative ? "-" + digits : digits, radix);
        if (value < min || value > max) {
            throw new NumberFormatException("Value " + value + " out of range from input " + text);
        }
        return value;
    }

    static Byte decodeByte(String text) {
        return new Byte((byte) decode(text, Byte.MIN_VALUE, Byte.MAX_VALUE));
    }

    static Short decodeShort(String text) {
        return new Short((short) decode(text, Short.MIN_VALUE, Short.MAX_VALUE));
    }

    static Integer decodeInt(String text) {
        return Integer.valueOf((int) decode(text, Integer.MIN_VALUE, Integer.MAX_VALUE));
    }

    static Long decodeLong(String text) {
        return Long.valueOf(decode(text, Long.MIN_VALUE, Long.MAX_VALUE));
    }

    /** The system property as a number, or null. */
    static String property(String name) {
        return name == null || name.length() == 0 ? null : System.getProperty(name);
    }
}
