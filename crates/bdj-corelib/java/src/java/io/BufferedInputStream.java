package java.io;

public class BufferedInputStream extends FilterInputStream {
    protected volatile byte[] buf;
    protected int count;
    protected int pos;
    protected int markpos = -1;
    protected int marklimit;

    public BufferedInputStream(InputStream in) {
        this(in, 8192);
    }

    public BufferedInputStream(InputStream in, int size) {
        super(in);
        if (size <= 0) {
            throw new IllegalArgumentException("Buffer size <= 0");
        }
        buf = new byte[size];
    }

    private void checkOpen() throws IOException {
        if (buf == null) {
            Host.fail("Stream closed");
        }
    }

    /**
     * Reads more once everything in the buffer has been read, and tells whether there was more. What
     * the mark still needs moves to the front, in a longer buffer if it fills this one.
     */
    private boolean refill() throws IOException {
        int held = markpos < 0 ? 0 : pos - markpos;
        if (held >= buf.length && held >= marklimit) {
            markpos = -1;
            held = 0;
        }
        byte[] next = held < buf.length ? buf : new byte[(int) Math.min(held * 2L, marklimit)];
        System.arraycopy(buf, pos - held, next, 0, held);
        buf = next;
        markpos = markpos < 0 ? -1 : 0;
        pos = held;
        count = held;
        count += Math.max(0, in.read(next, held, next.length - held));
        return count > pos;
    }

    public synchronized int read() throws IOException {
        checkOpen();
        return pos < count || refill() ? buf[pos++] & 0xff : -1;
    }

    /** Goes on for as long as the source has bytes ready. */
    public synchronized int read(byte[] b, int off, int len) throws IOException {
        checkOpen();
        if (off < 0 || len < 0 || len > b.length - off) {
            Host.badRange(-1, -1, -1);
        }
        int total = 0;
        while (total < len && (total == 0 || pos < count || in.available() > 0)) {
            int n = -1;
            if (pos >= count && markpos < 0 && len - total >= buf.length) {
                n = in.read(b, off + total, len - total);
            } else if (pos < count || refill()) {
                n = Math.min(count - pos, len - total);
                System.arraycopy(buf, pos, b, off + total, n);
                pos += n;
            }
            if (n <= 0) {
                return total == 0 ? n : total;
            }
            total += n;
        }
        return total;
    }

    public synchronized long skip(long n) throws IOException {
        checkOpen();
        if (n <= 0) {
            return 0;
        }
        if (pos >= count && markpos < 0) {
            return in.skip(n);
        }
        if (pos >= count && !refill()) {
            return 0;
        }
        int step = (int) Math.min(count - pos, n);
        pos += step;
        return step;
    }

    public synchronized int available() throws IOException {
        checkOpen();
        return count - pos + in.available();
    }

    public synchronized void mark(int readlimit) {
        marklimit = readlimit;
        markpos = pos;
    }

    public synchronized void reset() throws IOException {
        checkOpen();
        if (markpos < 0) {
            Host.fail("Resetting to invalid mark");
        }
        pos = markpos;
    }

    public boolean markSupported() {
        return true;
    }

    public void close() throws IOException {
        if (buf != null) {
            buf = null;
            InputStream source = in;
            in = null;
            if (source != null) {
                source.close();
            }
        }
    }
}
