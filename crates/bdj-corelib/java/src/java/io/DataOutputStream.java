package java.io;

public class DataOutputStream extends FilterOutputStream implements DataOutput {
    protected int written;

    public DataOutputStream(OutputStream out) {
        super(out);
    }

    private void count(int n) {
        int total = written + n;
        written = total < 0 ? Integer.MAX_VALUE : total;
    }

    public synchronized void write(int b) throws IOException {
        out.write(b);
        count(1);
    }

    public synchronized void write(byte[] b, int off, int len) throws IOException {
        out.write(b, off, len);
        count(len);
    }

    public void flush() throws IOException {
        out.flush();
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

    public final int size() {
        return written;
    }
}
