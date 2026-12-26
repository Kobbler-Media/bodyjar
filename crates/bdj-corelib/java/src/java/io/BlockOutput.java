package java.io;

/** Buffers a serialised stream, marking runs of primitive data as blocks while in block mode. */
final class BlockOutput extends OutputStream implements ObjectStreamConstants {
    private final OutputStream out;
    private final byte[] buffer = new byte[1024];
    private int count;
    private boolean blocks;

    BlockOutput(OutputStream out) {
        this.out = out;
    }

    /** Returns the mode it replaces. */
    boolean setBlocks(boolean on) throws IOException {
        boolean was = blocks;
        if (was != on) {
            drain();
            blocks = on;
        }
        return was;
    }

    boolean inBlocks() {
        return blocks;
    }

    void drain() throws IOException {
        if (count == 0) {
            return;
        }
        if (blocks) {
            if (count <= 0xff) {
                out.write(TC_BLOCKDATA);
            } else {
                out.write(TC_BLOCKDATALONG);
                out.write(0);
                out.write(0);
                out.write(count >> 8);
            }
            out.write(count);
        }
        out.write(buffer, 0, count);
        count = 0;
    }

    public void write(int b) throws IOException {
        if (count == buffer.length) {
            drain();
        }
        buffer[count++] = (byte) b;
    }

    public void write(byte[] b, int off, int len) throws IOException {
        while (len > 0) {
            if (count == buffer.length) {
                drain();
            }
            int n = Math.min(len, buffer.length - count);
            System.arraycopy(b, off, buffer, count, n);
            count += n;
            off += n;
            len -= n;
        }
    }

    public void flush() throws IOException {
        drain();
        out.flush();
    }

    public void close() throws IOException {
        flush();
        out.close();
    }
}
