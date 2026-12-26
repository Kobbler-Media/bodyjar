package java.io;

public abstract class InputStream implements Closeable {
    public InputStream() {}

    public abstract int read() throws IOException;

    public int read(byte[] b) throws IOException {
        return read(b, 0, b.length);
    }

    public int read(byte[] b, int off, int len) throws IOException {
        if (off < 0 || len < 0 || len > b.length - off) {
            Host.badRange(off, len, b.length);
        }
        if (len == 0) {
            return 0;
        }
        int c = read();
        if (c == -1) {
            return -1;
        }
        b[off] = (byte) c;
        int n = 1;
        try {
            for (; n < len; n++) {
                c = read();
                if (c == -1) {
                    break;
                }
                b[off + n] = (byte) c;
            }
        } catch (IOException e) {
            // Reported by the next read, as in the JDK.
        }
        return n;
    }

    public long skip(long n) throws IOException {
        if (n <= 0) {
            return 0;
        }
        byte[] scratch = new byte[(int) Math.min(2048L, n)];
        long left = n;
        while (left > 0) {
            int got = read(scratch, 0, (int) Math.min((long) scratch.length, left));
            if (got < 0) {
                break;
            }
            left -= got;
        }
        return n - left;
    }

    public int available() throws IOException {
        return 0;
    }

    public void close() throws IOException {}

    public synchronized void mark(int readlimit) {}

    public synchronized void reset() throws IOException {
        throw new IOException("mark/reset not supported");
    }

    public boolean markSupported() {
        return false;
    }
}
