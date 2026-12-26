package java.io;

public class CharArrayWriter extends Writer {
    protected char[] buf;
    protected int count;

    public CharArrayWriter() {
        this(32);
    }

    public CharArrayWriter(int size) {
        if (size < 0) {
            throw new IllegalArgumentException("Negative initial size: " + size);
        }
        buf = new char[size];
    }

    private void room(int more) {
        if (count + more > buf.length) {
            char[] grown = new char[Math.max(buf.length * 2, count + more)];
            System.arraycopy(buf, 0, grown, 0, count);
            buf = grown;
        }
    }

    public void write(int c) {
        synchronized (lock) {
            room(1);
            buf[count++] = (char) c;
        }
    }

    public void write(char[] in, int off, int len) {
        if (off < 0 || len < 0 || off > in.length - len) {
            throw new IndexOutOfBoundsException();
        }
        synchronized (lock) {
            room(len);
            System.arraycopy(in, off, buf, count, len);
            count += len;
        }
    }

    public void write(String in, int off, int len) {
        synchronized (lock) {
            room(len);
            in.getChars(off, off + len, buf, count);
            count += len;
        }
    }

    public CharArrayWriter append(CharSequence s) {
        String text = String.valueOf(s);
        write(text, 0, text.length());
        return this;
    }

    public CharArrayWriter append(CharSequence s, int start, int end) {
        return append(String.valueOf(s).substring(start, end));
    }

    public CharArrayWriter append(char c) {
        write(c);
        return this;
    }

    public void writeTo(Writer out) throws IOException {
        synchronized (lock) {
            out.write(buf, 0, count);
        }
    }

    public void reset() {
        count = 0;
    }

    public char[] toCharArray() {
        synchronized (lock) {
            char[] out = new char[count];
            System.arraycopy(buf, 0, out, 0, count);
            return out;
        }
    }

    public int size() {
        return count;
    }

    public String toString() {
        synchronized (lock) {
            return new String(buf, 0, count);
        }
    }

    public void flush() {}

    public void close() {}
}
