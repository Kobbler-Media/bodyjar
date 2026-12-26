package java.util.zip;

import java.io.FilterOutputStream;
import java.io.IOException;
import java.io.OutputStream;

public class CheckedOutputStream extends FilterOutputStream {
    private final Checksum sum;

    public CheckedOutputStream(OutputStream out, Checksum sum) {
        super(out);
        this.sum = sum;
    }

    public void write(int b) throws IOException {
        out.write(b);
        sum.update(b);
    }

    public void write(byte[] b, int off, int len) throws IOException {
        out.write(b, off, len);
        sum.update(b, off, len);
    }

    public Checksum getChecksum() {
        return sum;
    }
}
