package java.io;

public class StringReader extends Reader {
    private String str;
    private int next;
    private int mark;

    public StringReader(String s) {
        s.length();
        str = s;
    }

    private void checkOpen() throws IOException {
        if (str == null) {
            Host.fail("Stream closed");
        }
    }

    public int read() throws IOException {
        synchronized (lock) {
            checkOpen();
            return next < str.length() ? str.charAt(next++) : -1;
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
            if (next >= str.length()) {
                return -1;
            }
            int n = Math.min(str.length() - next, len);
            str.getChars(next, next + n, cbuf, off);
            next += n;
            return n;
        }
    }

    public long skip(long n) throws IOException {
        synchronized (lock) {
            checkOpen();
            long r = Math.max((long) -next, Math.min((long) (str.length() - next), n));
            if (next >= str.length()) {
                return 0;
            }
            next += (int) r;
            return r;
        }
    }

    public boolean ready() throws IOException {
        checkOpen();
        return true;
    }

    public boolean markSupported() {
        return true;
    }

    public void mark(int readAheadLimit) throws IOException {
        if (readAheadLimit < 0) {
            throw new IllegalArgumentException("Read-ahead limit < 0");
        }
        checkOpen();
        mark = next;
    }

    public void reset() throws IOException {
        checkOpen();
        next = mark;
    }

    public void close() {
        str = null;
    }
}
