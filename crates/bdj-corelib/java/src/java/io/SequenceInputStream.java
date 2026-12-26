package java.io;

import java.util.Enumeration;
import java.util.Vector;

public class SequenceInputStream extends InputStream {
    private final Enumeration rest;
    private InputStream in;

    public SequenceInputStream(Enumeration streams) {
        rest = streams;
        advance();
    }

    public SequenceInputStream(InputStream first, InputStream second) {
        Vector both = new Vector(2);
        both.addElement(first);
        both.addElement(second);
        rest = both.elements();
        advance();
    }

    private void advance() {
        in = null;
        if (rest.hasMoreElements()) {
            in = (InputStream) rest.nextElement();
            if (in == null) {
                throw new NullPointerException();
            }
        }
    }

    private void next() throws IOException {
        if (in != null) {
            in.close();
        }
        advance();
    }

    public int available() throws IOException {
        return in == null ? 0 : in.available();
    }

    public int read() throws IOException {
        for (; in != null; next()) {
            int b = in.read();
            if (b >= 0) {
                return b;
            }
        }
        return -1;
    }

    public int read(byte[] out, int off, int len) throws IOException {
        if (in == null) {
            return -1;
        }
        if (off < 0 || len < 0 || off > out.length - len) {
            throw new IndexOutOfBoundsException();
        }
        if (len == 0) {
            return 0;
        }
        for (; in != null; next()) {
            int n = in.read(out, off, len);
            if (n > 0) {
                return n;
            }
        }
        return -1;
    }

    public void close() throws IOException {
        while (in != null) {
            next();
        }
    }
}
