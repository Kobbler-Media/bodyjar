package java.util.zip;

import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.PushbackInputStream;

public class GZIPInputStream extends InflaterInputStream {
    public static final int GZIP_MAGIC = 0x8b1f;

    private static final int HAS_CHECK = 2;
    private static final int HAS_EXTRA = 4;
    private static final int HAS_NAME = 8;
    private static final int HAS_COMMENT = 16;

    protected CRC32 crc = new CRC32();
    protected boolean eos;

    public GZIPInputStream(InputStream in) throws IOException {
        this(in, 512);
    }

    public GZIPInputStream(InputStream in, int size) throws IOException {
        super(in == null ? null : new PushbackInputStream(in, Math.max(size, 1)), new Inflater(true), size, true);
        if (!readHeader(next())) {
            throw new ZipException("Not in GZIP format");
        }
    }

    private int next() throws IOException {
        int b = in.read();
        if (b == -1) {
            throw new EOFException();
        }
        return b;
    }

    /** Whether {@code first} and what follows it begin a member; reads its header if so. */
    private boolean readHeader(int first) throws IOException {
        if ((first | next() << 8) != GZIP_MAGIC) {
            return false;
        }
        if (next() != Deflater.DEFLATED) {
            throw new ZipException("Unsupported compression method");
        }
        int flags = next();
        for (int i = 0; i < 6; i++) {
            next();
        }
        if ((flags & HAS_EXTRA) != 0) {
            for (int n = next() | next() << 8; n > 0; n--) {
                next();
            }
        }
        if ((flags & HAS_NAME) != 0) {
            skipText();
        }
        if ((flags & HAS_COMMENT) != 0) {
            skipText();
        }
        if ((flags & HAS_CHECK) != 0) {
            next();
            next();
        }
        return true;
    }

    private void skipText() throws IOException {
        while (next() != 0) {
            continue;
        }
    }

    public int read(byte[] b, int off, int len) throws IOException {
        checkOpen();
        while (!eos) {
            int n = super.read(b, off, len);
            if (n != -1) {
                crc.update(b, off, n);
                return n;
            }
            eos = !nextMember();
        }
        return -1;
    }

    /** Check the trailer; true if another member follows it. */
    private boolean nextMember() throws IOException {
        int left = inf.getRemaining();
        if (left > 0) {
            ((PushbackInputStream) in).unread(buf, len - left, left);
        }
        byte[] trailer = new byte[8];
        for (int i = 0; i < trailer.length; i++) {
            trailer[i] = (byte) next();
        }
        if (Fields.u4(trailer, 0) != crc.getValue() || Fields.u4(trailer, 4) != (inf.getBytesWritten() & 0xffffffffL)) {
            throw new ZipException("Corrupt GZIP trailer");
        }
        int first = in.available() > 0 ? in.read() : -1;
        try {
            if (first == -1 || !readHeader(first)) {
                return false;
            }
        } catch (IOException e) {
            // What follows the last member is not the reader's concern.
            return false;
        }
        inf.reset();
        crc.reset();
        return true;
    }

    public void close() throws IOException {
        super.close();
        eos = true;
    }
}
