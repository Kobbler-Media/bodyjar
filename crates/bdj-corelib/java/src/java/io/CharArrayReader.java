package java.io;

public class CharArrayReader extends Reader {
    protected char[] buf;
    protected int pos;
    protected int markedPos;
    protected int count;

    public CharArrayReader(char[] buf) {
        this.buf = buf;
        count = buf.length;
    }

    public CharArrayReader(char[] buf, int offset, int length) {
        if (offset < 0 || offset > buf.length || length < 0 || offset + length < 0) {
            throw new IllegalArgumentException();
        }
        this.buf = buf;
        pos = offset;
        count = Math.min(offset + length, buf.length);
        markedPos = offset;
    }

    private void check() throws IOException {
        if (buf == null) {
            throw new IOException("Stream closed");
        }
    }

    public int read() throws IOException {
        synchronized (lock) {
            check();
            return pos >= count ? -1 : buf[pos++];
        }
    }

    public int read(char[] out, int off, int len) throws IOException {
        synchronized (lock) {
            check();
            if (off < 0 || len < 0 || off > out.length - len) {
                throw new IndexOutOfBoundsException();
            }
            if (pos >= count) {
                return -1;
            }
            int n = Math.min(len, count - pos);
            System.arraycopy(buf, pos, out, off, n);
            pos += n;
            return n;
        }
    }

    public long skip(long n) throws IOException {
        synchronized (lock) {
            check();
            int skipped = (int) Math.max(Math.min(n, count - pos), 0);
            pos += skipped;
            return skipped;
        }
    }

    public boolean ready() throws IOException {
        synchronized (lock) {
            check();
            return count > pos;
        }
    }

    public boolean markSupported() {
        return true;
    }

    public void mark(int limit) throws IOException {
        synchronized (lock) {
            check();
            markedPos = pos;
        }
    }

    public void reset() throws IOException {
        synchronized (lock) {
            check();
            pos = markedPos;
        }
    }

    public void close() {
        synchronized (lock) {
            buf = null;
        }
    }
}
