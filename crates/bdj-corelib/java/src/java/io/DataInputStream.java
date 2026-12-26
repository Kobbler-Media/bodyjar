package java.io;

public class DataInputStream extends FilterInputStream implements DataInput {
    private final byte[] word = new byte[8];

    public DataInputStream(InputStream in) {
        super(in);
    }

    public final int read(byte[] b) throws IOException {
        return in.read(b, 0, b.length);
    }

    public final int read(byte[] b, int off, int len) throws IOException {
        return in.read(b, off, len);
    }

    public final boolean readBoolean() throws IOException {
        return readUnsignedByte() != 0;
    }

    public final byte readByte() throws IOException {
        return (byte) readUnsignedByte();
    }

    public final int readUnsignedByte() throws IOException {
        int b = in.read();
        if (b < 0) {
            throw new EOFException();
        }
        return b;
    }

    public final short readShort() throws IOException {
        return (short) readUnsignedShort();
    }

    public final int readUnsignedShort() throws IOException {
        return readUnsignedByte() << 8 | readUnsignedByte();
    }

    public final char readChar() throws IOException {
        return (char) readUnsignedShort();
    }

    public final int readInt() throws IOException {
        readFully(word, 0, 4);
        return BigEndian.intAt(word, 0);
    }

    public final long readLong() throws IOException {
        readFully(word, 0, 8);
        return BigEndian.longAt(word, 0);
    }

    public final float readFloat() throws IOException {
        return Float.intBitsToFloat(readInt());
    }

    public final double readDouble() throws IOException {
        return Double.longBitsToDouble(readLong());
    }

    public final void readFully(byte[] b) throws IOException {
        readFully(b, 0, b.length);
    }

    public final void readFully(byte[] b, int off, int len) throws IOException {
        if (off < 0 || len < 0 || len > b.length - off) {
            Host.badRange(off, len, b.length);
        }
        int n = 0;
        while (n < len) {
            int got = in.read(b, off + n, len - n);
            if (got < 0) {
                throw new EOFException();
            }
            n += got;
        }
    }

    public final int skipBytes(int n) throws IOException {
        int total = 0;
        int got;
        while (total < n && (got = (int) in.skip(n - total)) > 0) {
            total += got;
        }
        return total;
    }

    public final String readLine() throws IOException {
        StringBuffer line = new StringBuffer();
        int c;
        while ((c = in.read()) != -1 && c != '\n') {
            if (c == '\r') {
                int next = in.read();
                if (next != '\n' && next != -1) {
                    if (!(in instanceof PushbackInputStream)) {
                        in = new PushbackInputStream(in);
                    }
                    ((PushbackInputStream) in).unread(next);
                }
                return line.toString();
            }
            line.append((char) c);
        }
        return c == -1 && line.length() == 0 ? null : line.toString();
    }

    public final String readUTF() throws IOException {
        return readUTF(this);
    }

    public static final String readUTF(DataInput in) throws IOException {
        byte[] encoded = new byte[in.readUnsignedShort()];
        in.readFully(encoded);
        return BigEndian.fromUtf(encoded);
    }
}
