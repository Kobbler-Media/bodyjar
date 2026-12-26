package java.io;

public class PushbackReader extends FilterReader {
    private char[] back;
    private int at;

    public PushbackReader(Reader in) {
        this(in, 1);
    }

    public PushbackReader(Reader in, int size) {
        super(in);
        if (size <= 0) {
            throw new IllegalArgumentException("size <= 0");
        }
        back = new char[size];
        at = size;
    }

    private void check() throws IOException {
        if (back == null) {
            throw new IOException("Stream closed");
        }
    }

    public int read() throws IOException {
        synchronized (lock) {
            check();
            return at < back.length ? back[at++] : super.read();
        }
    }

    public int read(char[] out, int off, int len) throws IOException {
        synchronized (lock) {
            check();
            if (off < 0 || len < 0 || off > out.length - len) {
                throw new IndexOutOfBoundsException();
            }
            int n = Math.min(back.length - at, len);
            System.arraycopy(back, at, out, off, n);
            at += n;
            if (n == len) {
                return n;
            }
            int more = super.read(out, off + n, len - n);
            return more >= 0 ? n + more : n > 0 ? n : -1;
        }
    }

    public void unread(int c) throws IOException {
        unread(new char[] {(char) c}, 0, 1);
    }

    public void unread(char[] in) throws IOException {
        unread(in, 0, in.length);
    }

    public void unread(char[] in, int off, int len) throws IOException {
        synchronized (lock) {
            check();
            if (len > at) {
                throw new IOException("Pushback buffer overflow");
            }
            System.arraycopy(in, off, back, at - len, len);
            at -= len;
        }
    }

    public boolean ready() throws IOException {
        synchronized (lock) {
            check();
            return at < back.length || super.ready();
        }
    }

    public long skip(long n) throws IOException {
        if (n < 0) {
            throw new IllegalArgumentException("skip value is negative");
        }
        synchronized (lock) {
            check();
            int held = (int) Math.min(back.length - at, n);
            at += held;
            return held == n ? n : held + super.skip(n - held);
        }
    }

    public boolean markSupported() {
        return false;
    }

    public void mark(int limit) throws IOException {
        throw new IOException("mark/reset not supported");
    }

    public void reset() throws IOException {
        throw new IOException("mark/reset not supported");
    }

    public void close() throws IOException {
        synchronized (lock) {
            super.close();
            back = null;
        }
    }
}
