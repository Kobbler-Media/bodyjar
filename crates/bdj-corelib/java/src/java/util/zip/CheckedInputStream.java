package java.util.zip;

import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;

public class CheckedInputStream extends FilterInputStream {
    private final Checksum sum;

    public CheckedInputStream(InputStream in, Checksum sum) {
        super(in);
        this.sum = sum;
    }

    public int read() throws IOException {
        int b = in.read();
        if (b != -1) {
            sum.update(b);
        }
        return b;
    }

    public int read(byte[] b, int off, int len) throws IOException {
        int n = in.read(b, off, len);
        if (n > 0) {
            sum.update(b, off, n);
        }
        return n;
    }

    public long skip(long n) throws IOException {
        byte[] scratch = new byte[512];
        long skipped = 0;
        while (skipped < n) {
            int got = read(scratch, 0, (int) Math.min(n - skipped, scratch.length));
            if (got == -1) {
                break;
            }
            skipped += got;
        }
        return skipped;
    }

    public Checksum getChecksum() {
        return sum;
    }
}
