package java.io;

public class BufferedReader extends Reader {
    private Reader in;
    private char[] buf;
    private int pos;
    private int count;
    private int markPos = -1;
    private int markLimit;
    private boolean skipLf;
    private boolean markedSkipLf;

    public BufferedReader(Reader in) {
        this(in, 8192);
    }

    public BufferedReader(Reader in, int size) {
        super(in);
        if (size <= 0) {
            throw new IllegalArgumentException("Buffer size <= 0");
        }
        this.in = in;
        this.buf = new char[size];
    }

    private void checkOpen() throws IOException {
        if (in == null) {
            throw new IOException("Stream closed");
        }
    }

    private boolean fill() throws IOException {
        int kept = 0;
        if (markPos >= 0) {
            kept = pos - markPos;
            if (kept >= markLimit) {
                markPos = -1;
                kept = 0;
            } else {
                char[] target = kept < buf.length ? buf : new char[Math.min(buf.length * 2, markLimit)];
                System.arraycopy(buf, markPos, target, 0, kept);
                buf = target;
                markPos = 0;
            }
        }
        pos = kept;
        count = kept;
        int n;
        do {
            n = in.read(buf, pos, buf.length - pos);
        } while (n == 0);
        if (n < 0) {
            return false;
        }
        count += n;
        return true;
    }

    private boolean more() throws IOException {
        if (pos >= count && !fill()) {
            return false;
        }
        if (skipLf) {
            skipLf = false;
            if (buf[pos] == '\n') {
                pos++;
                return pos < count || fill();
            }
        }
        return true;
    }

    public int read() throws IOException {
        synchronized (lock) {
            checkOpen();
            return more() ? buf[pos++] : -1;
        }
    }

    public int read(char[] cbuf, int off, int len) throws IOException {
        synchronized (lock) {
            checkOpen();
            if (off < 0 || len < 0 || len > cbuf.length - off) {
                Host.badRange(off, len, cbuf.length);
            }
            if (len == 0) {
                return 0;
            }
            int n = 0;
            while (n < len && (n == 0 || pos < count || in.ready())) {
                if (!more()) {
                    return n == 0 ? -1 : n;
                }
                int k = Math.min(len - n, count - pos);
                System.arraycopy(buf, pos, cbuf, off + n, k);
                pos += k;
                n += k;
            }
            return n;
        }
    }

    public String readLine() throws IOException {
        synchronized (lock) {
            checkOpen();
            StringBuffer line = null;
            while (more()) {
                int start = pos;
                while (pos < count && buf[pos] != '\n' && buf[pos] != '\r') {
                    pos++;
                }
                if (line == null) {
                    line = new StringBuffer(80);
                }
                line.append(buf, start, pos - start);
                if (pos < count) {
                    skipLf = buf[pos++] == '\r';
                    break;
                }
            }
            return line == null ? null : line.toString();
        }
    }

    public boolean ready() throws IOException {
        synchronized (lock) {
            checkOpen();
            if (skipLf && (pos < count || in.ready()) && !more()) {
                return false;
            }
            return pos < count || in.ready();
        }
    }

    public boolean markSupported() {
        return true;
    }

    public void mark(int readAheadLimit) throws IOException {
        if (readAheadLimit < 0) {
            throw new IllegalArgumentException("Read-ahead limit < 0");
        }
        synchronized (lock) {
            checkOpen();
            markLimit = readAheadLimit;
            markPos = pos;
            markedSkipLf = skipLf;
        }
    }

    public void reset() throws IOException {
        synchronized (lock) {
            checkOpen();
            if (markPos < 0) {
                throw new IOException(markLimit > 0 ? "Mark invalid" : "Stream not marked");
            }
            pos = markPos;
            skipLf = markedSkipLf;
        }
    }

    public void close() throws IOException {
        synchronized (lock) {
            if (in != null) {
                in.close();
                in = null;
                buf = null;
            }
        }
    }
}
