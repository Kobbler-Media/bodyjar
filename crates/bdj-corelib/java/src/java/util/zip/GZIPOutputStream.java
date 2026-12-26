package java.util.zip;

import java.io.IOException;
import java.io.OutputStream;

public class GZIPOutputStream extends DeflaterOutputStream {
    /** Deflated, no name, no time, from an unknown system. */
    private static final byte[] HEADER = {0x1f, (byte) 0x8b, 8, 0, 0, 0, 0, 0, 0, (byte) 0xff};

    protected CRC32 crc = new CRC32();
    private boolean ended;

    public GZIPOutputStream(OutputStream out) throws IOException {
        this(out, 512);
    }

    public GZIPOutputStream(OutputStream out, int size) throws IOException {
        super(out, new Deflater(Deflater.DEFAULT_COMPRESSION, true), size, true);
        out.write(HEADER);
    }

    public synchronized void write(byte[] b, int off, int len) throws IOException {
        super.write(b, off, len);
        crc.update(b, off, len);
    }

    public void finish() throws IOException {
        if (ended) {
            return;
        }
        super.finish();
        ended = true;
        byte[] trailer = new byte[8];
        Fields.put4(trailer, 0, crc.getValue());
        Fields.put4(trailer, 4, def.getBytesRead());
        out.write(trailer);
    }
}
