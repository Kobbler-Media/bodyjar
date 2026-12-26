package java.io;

public class PushbackInputStream extends FilterInputStream {
    protected byte[] buf;
    protected int pos;

    public PushbackInputStream(InputStream in) {
        this(in, 1);
    }

    public PushbackInputStream(InputStream in, int size) {
        super(in);
        if (size <= 0) {
            throw new IllegalArgumentException("size <= 0");
        }
        buf = new byte[size];
        pos = size;
    }

    private void checkOpen() throws IOException {
        if (in == null) {
            throw new IOException("Stream closed");
        }
    }

    public int read() throws IOException {
        checkOpen();
        return pos < buf.length ? buf[pos++] & 0xff : in.read();
    }

    public int read(byte[] b, int off, int len) throws IOException {
        checkOpen();
        if (off < 0 || len < 0 || len > b.length - off) {
            Host.badRange(off, len, b.length);
        }
        if (len == 0) {
            return 0;
        }
        int held = Math.min(buf.length - pos, len);
        System.arraycopy(buf, pos, b, off, held);
        pos += held;
        if (held == len) {
            return len;
        }
        int got = in.read(b, off + held, len - held);
        if (got == -1) {
            return held == 0 ? -1 : held;
        }
        return held + got;
    }

    public void unread(int b) throws IOException {
        checkOpen();
        if (pos == 0) {
            throw new IOException("Push back buffer is full");
        }
        buf[--pos] = (byte) b;
    }

    public void unread(byte[] b) throws IOException {
        unread(b, 0, b.length);
    }

    public void unread(byte[] b, int off, int len) throws IOException {
        checkOpen();
        if (len > pos) {
            throw new IOException("Push back buffer is full");
        }
        pos -= len;
        System.arraycopy(b, off, buf, pos, len);
    }

    public int available() throws IOException {
        checkOpen();
        return buf.length - pos + in.available();
    }

    public long skip(long n) throws IOException {
        checkOpen();
        if (n <= 0) {
            return 0;
        }
        long held = Math.min((long) (buf.length - pos), n);
        pos += (int) held;
        return held == n ? n : held + in.skip(n - held);
    }

    public boolean markSupported() {
        return false;
    }

    public synchronized void mark(int readlimit) {}

    public synchronized void reset() throws IOException {
        throw new IOException("mark/reset not supported");
    }

    public synchronized void close() throws IOException {
        if (in != null) {
            in.close();
            in = null;
            pos = buf.length;
        }
    }
}
