package java.io;

/** Byte-order and modified-UTF-8 conversions shared by the data streams and RandomAccessFile. */
final class BigEndian {
    private BigEndian() {}

    static int intAt(byte[] b, int at) {
        return (b[at] & 0xff) << 24 | (b[at + 1] & 0xff) << 16 | (b[at + 2] & 0xff) << 8 | b[at + 3] & 0xff;
    }

    static long longAt(byte[] b, int at) {
        return (long) intAt(b, at) << 32 | intAt(b, at + 4) & 0xffffffffL;
    }

    static byte[] ofShort(int v) {
        return new byte[] {(byte) (v >>> 8), (byte) v};
    }

    static byte[] ofInt(int v) {
        return new byte[] {(byte) (v >>> 24), (byte) (v >>> 16), (byte) (v >>> 8), (byte) v};
    }

    static byte[] ofLong(long v) {
        byte[] b = new byte[8];
        for (int i = 7; i >= 0; i--) {
            b[i] = (byte) v;
            v >>>= 8;
        }
        return b;
    }

    static byte[] lowBytes(String s) {
        byte[] b = new byte[s.length()];
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte) s.charAt(i);
        }
        return b;
    }

    static byte[] charBytes(String s) {
        byte[] b = new byte[s.length() * 2];
        for (int i = 0; i < s.length(); i++) {
            b[2 * i] = (byte) (s.charAt(i) >>> 8);
            b[2 * i + 1] = (byte) s.charAt(i);
        }
        return b;
    }

    /** The {@code writeUTF} form: a two-byte length, then modified UTF-8. */
    static byte[] utf(String s) throws IOException {
        int chars = s.length();
        long size = 0;
        for (int i = 0; i < chars; i++) {
            size += width(s.charAt(i));
        }
        if (size > 65535) {
            String shown = chars > 16 ? s.substring(0, 8) + "..." + s.substring(chars - 8) : s;
            throw new UTFDataFormatException("encoded string (" + shown + ") too long: " + size + " bytes");
        }
        byte[] b = new byte[(int) size + 2];
        b[0] = (byte) (size >>> 8);
        b[1] = (byte) size;
        int at = 2;
        for (int i = 0; i < chars; i++) {
            char c = s.charAt(i);
            switch (width(c)) {
                case 1:
                    b[at++] = (byte) c;
                    break;
                case 2:
                    b[at++] = (byte) (0xc0 | c >> 6);
                    b[at++] = (byte) (0x80 | c & 0x3f);
                    break;
                default:
                    b[at++] = (byte) (0xe0 | c >> 12);
                    b[at++] = (byte) (0x80 | c >> 6 & 0x3f);
                    b[at++] = (byte) (0x80 | c & 0x3f);
            }
        }
        return b;
    }

    static int width(char c) {
        if (c >= 0x01 && c <= 0x7f) {
            return 1;
        }
        return c > 0x7ff ? 3 : 2;
    }

    static String fromUtf(byte[] b) throws IOException {
        char[] chars = new char[b.length];
        int n = 0;
        int at = 0;
        while (at < b.length) {
            int c = b[at] & 0xff;
            int kind = c >> 4;
            if (kind <= 7) {
                at++;
                chars[n++] = (char) c;
            } else if (kind == 12 || kind == 13) {
                at += 2;
                partial(at, b.length);
                chars[n++] = (char) ((c & 0x1f) << 6 | tail(b, at - 1, at));
            } else if (kind == 14) {
                at += 3;
                partial(at, b.length);
                chars[n++] = (char) ((c & 0x0f) << 12 | tail(b, at - 2, at - 1) << 6 | tail(b, at - 1, at - 1));
            } else {
                throw new UTFDataFormatException("malformed input around byte " + at);
            }
        }
        return new String(chars, 0, n);
    }

    private static void partial(int at, int length) throws IOException {
        if (at > length) {
            throw new UTFDataFormatException("malformed input: partial character at end");
        }
    }

    private static int tail(byte[] b, int at, int reported) throws IOException {
        if ((b[at] & 0xc0) != 0x80) {
            throw new UTFDataFormatException("malformed input around byte " + reported);
        }
        return b[at] & 0x3f;
    }
}
