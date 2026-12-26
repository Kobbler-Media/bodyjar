package java.io;

public class BufferedWriter extends Writer {
    private Writer out;
    private final char[] buf;
    private int count;

    public BufferedWriter(Writer out) {
        this(out, 8192);
    }

    public BufferedWriter(Writer out, int size) {
        super(out);
        if (size <= 0) {
            throw new IllegalArgumentException("Buffer size <= 0");
        }
        this.out = out;
        this.buf = new char[size];
    }

    private void drain() throws IOException {
        if (out == null) {
            throw new IOException("Stream closed");
        }
        if (count > 0) {
            out.write(buf, 0, count);
            count = 0;
        }
    }

    public void write(int c) throws IOException {
        synchronized (lock) {
            if (out == null || count >= buf.length) {
                drain();
            }
            buf[count++] = (char) c;
        }
    }

    public void write(char[] cbuf, int off, int len) throws IOException {
        synchronized (lock) {
            if (off < 0 || len < 0 || len > cbuf.length - off) {
                Host.badRange(off, len, cbuf.length);
            }
            if (out == null || len > buf.length - count) {
                drain();
            }
            if (len >= buf.length) {
                out.write(cbuf, off, len);
                return;
            }
            System.arraycopy(cbuf, off, buf, count, len);
            count += len;
        }
    }

    public void newLine() throws IOException {
        write("\n");
    }

    public void flush() throws IOException {
        synchronized (lock) {
            drain();
            out.flush();
        }
    }

    public void close() throws IOException {
        synchronized (lock) {
            if (out != null) {
                try {
                    drain();
                } finally {
                    out.close();
                    out = null;
                }
            }
        }
    }
}
