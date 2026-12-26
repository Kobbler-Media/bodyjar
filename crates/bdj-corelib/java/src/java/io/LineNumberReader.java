package java.io;

public class LineNumberReader extends BufferedReader {
    private int line;
    private int markedLine;
    /** The last character read was a '\r', whose '\n' is still to be dropped. */
    private boolean skipFeed;
    private boolean markedSkipFeed;

    public LineNumberReader(Reader in) {
        super(in);
    }

    public LineNumberReader(Reader in, int size) {
        super(in, size);
    }

    public int getLineNumber() {
        return line;
    }

    public void setLineNumber(int line) {
        this.line = line;
    }

    public int read() throws IOException {
        synchronized (lock) {
            int c = super.read();
            if (skipFeed && c == '\n') {
                c = super.read();
            }
            skipFeed = c == '\r';
            if (c == '\r' || c == '\n') {
                line++;
                return '\n';
            }
            return c;
        }
    }

    public int read(char[] out, int off, int len) throws IOException {
        synchronized (lock) {
            int n = super.read(out, off, len);
            for (int i = off; i < off + n; i++) {
                char c = out[i];
                if (c == '\r' || c == '\n' && !skipFeed) {
                    line++;
                }
                skipFeed = c == '\r';
            }
            return n;
        }
    }

    public String readLine() throws IOException {
        synchronized (lock) {
            StringBuffer text = new StringBuffer();
            int c;
            while ((c = read()) >= 0) {
                if (c == '\n') {
                    return text.toString();
                }
                text.append((char) c);
            }
            if (text.length() == 0) {
                return null;
            }
            line++;
            return text.toString();
        }
    }

    public long skip(long n) throws IOException {
        if (n < 0) {
            throw new IllegalArgumentException("skip() value is negative");
        }
        synchronized (lock) {
            char[] dropped = new char[(int) Math.min(n, 1024)];
            long left = n;
            while (left > 0) {
                int got = read(dropped, 0, (int) Math.min(left, dropped.length));
                if (got < 0) {
                    break;
                }
                left -= got;
            }
            return n - left;
        }
    }

    public void mark(int limit) throws IOException {
        synchronized (lock) {
            // One more, for the '\n' that may be dropped.
            super.mark(skipFeed ? limit + 1 : limit);
            markedLine = line;
            markedSkipFeed = skipFeed;
        }
    }

    public void reset() throws IOException {
        synchronized (lock) {
            super.reset();
            line = markedLine;
            skipFeed = markedSkipFeed;
        }
    }
}
