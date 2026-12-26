package java.util.zip;

import java.io.UnsupportedEncodingException;

/** Little-endian fields of zip records, and the records' shapes. */
final class Fields {
    /** Flag bits: the content is encrypted, and its sizes follow it. */
    static final int ENCRYPTED = 1;
    static final int SIZES_FOLLOW = 8;

    private Fields() {}

    static int u2(byte[] b, int at) {
        return b[at] & 255 | (b[at + 1] & 255) << 8;
    }

    static int s4(byte[] b, int at) {
        return u2(b, at) | u2(b, at + 2) << 16;
    }

    static long u4(byte[] b, int at) {
        return s4(b, at) & 0xffffffffL;
    }

    static String text(byte[] b, int off, int len) throws UnsupportedEncodingException {
        return new String(b, off, len, "UTF-8");
    }

    static byte[] slice(byte[] b, int off, int len) {
        if (len == 0) {
            return null;
        }
        byte[] out = new byte[len];
        System.arraycopy(b, off, out, 0, len);
        return out;
    }

    static void put2(byte[] b, int at, int value) {
        b[at] = (byte) value;
        b[at + 1] = (byte) (value >> 8);
    }

    static void put4(byte[] b, int at, long value) {
        put2(b, at, (int) value);
        put2(b, at + 2, (int) (value >> 16));
    }

    static byte[] bytes(String text) {
        return text.getBytes();
    }
}
