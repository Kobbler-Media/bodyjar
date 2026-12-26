package java.io;

public class RandomAccessFile implements DataOutput, DataInput, Closeable {
    private final FileDescriptor fd;
    private final boolean writable;
    private final byte[] word = new byte[8];

    public RandomAccessFile(String name, String mode) throws FileNotFoundException {
        if (!mode.equals("r") && !mode.equals("rw") && !mode.equals("rws") && !mode.equals("rwd")) {
            Host.badMode(mode);
        }
        writable = !mode.equals("r");
        fd = writable ? FileDescriptor.openForWrite(name, true, false) : FileDescriptor.openForRead(name);
    }

    public RandomAccessFile(File file, String mode) throws FileNotFoundException {
        this(file.getPath(), mode);
    }

    public final FileDescriptor getFD() throws IOException {
        return fd;
    }

    public int read() throws IOException {
        return fd.read();
    }

    public int read(byte[] b) throws IOException {
        return fd.read(b, 0, b.length);
    }

    public int read(byte[] b, int off, int len) throws IOException {
        return fd.read(b, off, len);
    }

    public int skipBytes(int n) throws IOException {
        fd.checkOpen();
        int k = Math.max(0, Math.min(n, fd.remaining()));
        fd.seek(fd.position() + k);
        return k;
    }

    public long getFilePointer() throws IOException {
        fd.checkOpen();
        return fd.position();
    }

    public void seek(long pos) throws IOException {
        fd.checkOpen();
        if (pos < 0) {
            Host.fail("Negative seek offset");
        }
        fd.seek((int) Math.min(pos, (long) Integer.MAX_VALUE));
    }

    public long length() throws IOException {
        fd.checkOpen();
        return fd.length();
    }

    private void checkWritable() throws IOException {
        fd.checkOpen();
        if (!writable) {
            throw new IOException("Bad file descriptor");
        }
    }

    public void setLength(long newLength) throws IOException {
        checkWritable();
        if (newLength < 0 || newLength > Integer.MAX_VALUE) {
            throw new IOException("Invalid argument");
        }
        fd.setLength((int) newLength);
    }

    public void write(int b) throws IOException {
        checkWritable();
        fd.write(b);
    }

    public void write(byte[] b) throws IOException {
        write(b, 0, b.length);
    }

    public void write(byte[] b, int off, int len) throws IOException {
        checkWritable();
        fd.write(b, off, len);
    }

    public void close() throws IOException {
        fd.close();
    }

    public final boolean readBoolean() throws IOException {
        return readUnsignedByte() != 0;
    }

    public final byte readByte() throws IOException {
        return (byte) readUnsignedByte();
    }

    public final int readUnsignedByte() throws IOException {
        int b = fd.read();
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
            int got = fd.read(b, off + n, len - n);
            if (got < 0) {
                throw new EOFException();
            }
            n += got;
        }
    }

    public final String readLine() throws IOException {
        StringBuffer line = new StringBuffer();
        int c;
        while ((c = fd.read()) != -1 && c != '\n') {
            if (c == '\r') {
                int at = fd.position();
                if (fd.read() != '\n') {
                    fd.seek(at);
                }
                return line.toString();
            }
            line.append((char) c);
        }
        return c == -1 && line.length() == 0 ? null : line.toString();
    }

    public final String readUTF() throws IOException {
        return DataInputStream.readUTF(this);
    }

    public final void writeBoolean(boolean v) throws IOException {
        write(v ? 1 : 0);
    }

    public final void writeByte(int v) throws IOException {
        write(v);
    }

    public final void writeShort(int v) throws IOException {
        write(BigEndian.ofShort(v), 0, 2);
    }

    public final void writeChar(int v) throws IOException {
        write(BigEndian.ofShort(v), 0, 2);
    }

    public final void writeInt(int v) throws IOException {
        write(BigEndian.ofInt(v), 0, 4);
    }

    public final void writeLong(long v) throws IOException {
        write(BigEndian.ofLong(v), 0, 8);
    }

    public final void writeFloat(float v) throws IOException {
        writeInt(Float.floatToIntBits(v));
    }

    public final void writeDouble(double v) throws IOException {
        writeLong(Double.doubleToLongBits(v));
    }

    public final void writeBytes(String s) throws IOException {
        write(BigEndian.lowBytes(s), 0, s.length());
    }

    public final void writeChars(String s) throws IOException {
        write(BigEndian.charBytes(s), 0, s.length() * 2);
    }

    public final void writeUTF(String s) throws IOException {
        byte[] encoded = BigEndian.utf(s);
        write(encoded, 0, encoded.length);
    }
}
