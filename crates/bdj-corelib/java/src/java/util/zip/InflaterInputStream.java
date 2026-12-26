package java.util.zip;

import java.io.EOFException;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;

public class InflaterInputStream extends FilterInputStream {
    protected Inflater inf;
    protected byte[] buf;
    protected int len;
    private boolean closed;
    private final boolean ownsInflater;

    public InflaterInputStream(InputStream in) {
        this(in, new Inflater(), 512, true);
    }

    public InflaterInputStream(InputStream in, Inflater inf) {
        this(in, inf, 512, false);
    }

    public InflaterInputStream(InputStream in, Inflater inf, int size) {
        this(in, inf, size, false);
    }

    InflaterInputStream(InputStream in, Inflater inf, int size, boolean ownsInflater) {
        super(in);
        if (in == null || inf == null) {
            throw new NullPointerException();
        }
        if (size <= 0) {
            throw new IllegalArgumentException("buffer size <= 0");
        }
        this.inf = inf;
        this.ownsInflater = ownsInflater;
        buf = new byte[size];
    }

    void checkOpen() throws IOException {
        if (closed) {
            throw new IOException("Stream closed");
        }
    }

    public int read() throws IOException {
        byte[] one = new byte[1];
        return read(one, 0, 1) == -1 ? -1 : one[0] & 255;
    }

    public int read(byte[] b, int off, int n) throws IOException {
        checkOpen();
        if (off < 0 || n < 0 || n > b.length - off) {
            throw new IndexOutOfBoundsException();
        }
        if (n == 0) {
            return 0;
        }
        try {
            while (true) {
                int produced = inf.inflate(b, off, n);
                if (produced != 0) {
                    return produced;
                }
                if (inf.finished()) {
                    return -1;
                }
                if (inf.needsInput()) {
                    fill();
                }
            }
        } catch (DataFormatException e) {
            throw new ZipException(e.getMessage() == null ? "Invalid ZLIB data format" : e.getMessage());
        }
    }

    protected void fill() throws IOException {
        checkOpen();
        len = in.read(buf, 0, buf.length);
        if (len == -1) {
            throw new EOFException("Unexpected end of ZLIB input stream");
        }
        inf.setInput(buf, 0, len);
    }

    public int available() throws IOException {
        checkOpen();
        return inf.finished() ? 0 : 1;
    }

    public long skip(long n) throws IOException {
        if (n < 0) {
            throw new IllegalArgumentException("negative skip length");
        }
        byte[] scratch = new byte[512];
        long skipped = 0;
        while (skipped < n) {
            int got = read(scratch, 0, (int) Math.min(n - skipped, scratch.length));
            if (got < 0) {
                break;
            }
            skipped += got;
        }
        return skipped;
    }

    public void close() throws IOException {
        if (!closed) {
            closed = true;
            if (ownsInflater) {
                inf.end();
            }
            in.close();
        }
    }

    public boolean markSupported() {
        return false;
    }

    public void mark(int limit) {}

    public void reset() throws IOException {
        throw new IOException("mark/reset not supported");
    }
}
