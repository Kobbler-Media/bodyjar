package java.security;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.math.BigInteger;

/** One DER value: its tag and contents, read in place; public only because the certificate packages need it. */
public final class Der {
    public static final int BOOLEAN = 1;
    public static final int INTEGER = 2;
    public static final int BIT_STRING = 3;
    public static final int OCTET_STRING = 4;
    public static final int NULL = 5;
    public static final int OID = 6;
    public static final int UTF8_STRING = 12;
    public static final int SEQUENCE = 0x30;
    public static final int SET = 0x31;

    public final int tag;
    private final byte[] data;
    private final int start;
    private final int from;
    private final int end;
    private int at;

    /** The value at {@code start}, which must end by {@code limit}. */
    private Der(byte[] data, int start, int limit) throws IOException {
        if (limit - start < 2) {
            throw new IOException("DER input ends early");
        }
        tag = data[start] & 255;
        int length = data[start + 1] & 255;
        int body = start + 2;
        if (length > 127) {
            int count = length & 127;
            if (count == 0 || count > 4 || count > limit - body) {
                throw new IOException("unsupported DER length");
            }
            length = 0;
            while (count-- > 0) {
                length = length << 8 | data[body++] & 255;
            }
        }
        if (length < 0 || length > limit - body) {
            throw new IOException("DER input ends early");
        }
        this.data = data;
        this.start = start;
        from = body;
        at = body;
        end = body + length;
    }

    /** Reads a value that must fill {@code data}. */
    public static Der of(byte[] data) throws IOException {
        Der value = new Der(data, 0, data.length);
        if (value.end != data.length) {
            throw new IOException("extra data after DER value");
        }
        return value;
    }

    /** Whether values inside this one are still unread. */
    public boolean more() {
        return at < end;
    }

    public int nextTag() {
        return more() ? data[at] & 255 : -1;
    }

    public Der next() throws IOException {
        Der value = new Der(data, at, end);
        at = value.end;
        return value;
    }

    public Der next(int expected) throws IOException {
        Der value = next();
        if (value.tag != expected) {
            throw new IOException("DER tag " + value.tag + " where " + expected + " belongs");
        }
        return value;
    }

    private byte[] range(int from) {
        byte[] out = new byte[end - from];
        System.arraycopy(data, from, out, 0, out.length);
        return out;
    }

    public byte[] contents() {
        return range(from);
    }

    /** The value with its tag and length. */
    public byte[] encoded() {
        return range(start);
    }

    public BigInteger integer() throws IOException {
        if (from == end) {
            throw new IOException("empty DER integer");
        }
        return new BigInteger(contents());
    }

    /** A bit string's bytes after the count of unused bits. */
    public byte[] bits() throws IOException {
        if (from == end) {
            throw new IOException("empty DER bit string");
        }
        return range(from + 1);
    }

    /** A bit string's bits, the first at index 0. */
    public boolean[] flags() throws IOException {
        byte[] bits = bits();
        boolean[] out = new boolean[Math.max(0, 8 * bits.length - (data[from] & 7))];
        for (int i = 0; i < out.length; i++) {
            out[i] = (bits[i >> 3] & 0x80 >> (i & 7)) != 0;
        }
        return out;
    }

    public String oid() throws IOException {
        StringBuffer out = new StringBuffer();
        long arc = 0;
        for (int i = from; i < end; i++) {
            if (arc >> 55 != 0) {
                throw new IOException("DER object identifier too large");
            }
            arc = arc << 7 | data[i] & 127;
            if (data[i] >= 0) {
                if (out.length() == 0) {
                    long first = Math.min(2, arc / 40);
                    out.append(first).append('.').append(arc - 40 * first);
                } else {
                    out.append('.').append(arc);
                }
                arc = 0;
            }
        }
        return out.toString();
    }

    public static byte[] encode(int tag, byte[] contents) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(tag);
        int length = contents.length;
        if (length > 127) {
            int count = length > 0xffffff ? 4 : length > 0xffff ? 3 : length > 0xff ? 2 : 1;
            out.write(128 | count);
            while (count-- > 0) {
                out.write(length >> 8 * count);
            }
        } else {
            out.write(length);
        }
        out.write(contents, 0, length);
        return out.toByteArray();
    }

    public static byte[] encode(int tag, byte[][] parts) {
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        for (int i = 0; i < parts.length; i++) {
            all.write(parts[i], 0, parts[i].length);
        }
        return encode(tag, all.toByteArray());
    }

    public static byte[] encode(BigInteger value) {
        return encode(INTEGER, value.toByteArray());
    }

    public static byte[] encodeBits(byte[] bytes) {
        return encode(BIT_STRING, new byte[][] {{0}, bytes});
    }

    public static byte[] encodeOid(String oid) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int dot = oid.indexOf('.');
        long arc = 40 * Long.parseLong(oid.substring(0, dot));
        while (dot >= 0) {
            int from = dot + 1;
            dot = oid.indexOf('.', from);
            arc += Long.parseLong(dot < 0 ? oid.substring(from) : oid.substring(from, dot));
            for (int shift = 56; shift > 0; shift -= 7) {
                if (arc >> shift != 0) {
                    out.write((int) (arc >> shift) | 128);
                }
            }
            out.write((int) arc & 127);
            arc = 0;
        }
        return encode(OID, out.toByteArray());
    }
}
