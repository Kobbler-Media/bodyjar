package java.io;

/** Reads a serialised stream; in block mode it ends where the current run of primitive data does. */
final class BlockInput extends InputStream implements ObjectStreamConstants {
    private static final int NOTHING = -2;

    private final InputStream in;
    private int peeked = NOTHING;
    private boolean blocks;
    /** What the block being read still holds. */
    private int left;
    /** The data ended with an object's fields, without a tag to say so. */
    boolean ended;

    BlockInput(InputStream in) {
        this.in = in;
    }

    boolean setBlocks(boolean on) {
        boolean was = blocks;
        blocks = on;
        left = 0;
        return was;
    }

    boolean inBlocks() {
        return blocks;
    }

    private int take() throws IOException {
        int b = peeked == NOTHING ? in.read() : peeked;
        peeked = NOTHING;
        return b;
    }

    private int need() throws IOException {
        int b = take();
        if (b < 0) {
            throw new EOFException();
        }
        return b;
    }

    /** The next tag, still to be read; -1 at the end. */
    int peek() throws IOException {
        if (peeked == NOTHING) {
            peeked = in.read();
        }
        return peeked;
    }

    /** What is left of the current block, starting the next one if there is none; 0 at the end of the data. */
    int remaining() throws IOException {
        while (left == 0 && !ended) {
            int tag = peek();
            if (tag == TC_BLOCKDATA) {
                take();
                left = need();
            } else if (tag == TC_BLOCKDATALONG) {
                take();
                left = need() << 24 | need() << 16 | need() << 8 | need();
                if (left < 0) {
                    throw new StreamCorruptedException("illegal block data header length: " + left);
                }
            } else {
                return 0;
            }
        }
        return left;
    }

    public int read() throws IOException {
        if (!blocks) {
            return take();
        }
        if (remaining() == 0) {
            return -1;
        }
        left--;
        return need();
    }

    public int read(byte[] b, int off, int len) throws IOException {
        if (len == 0) {
            return 0;
        }
        if (blocks) {
            len = Math.min(len, remaining());
            if (len == 0) {
                return -1;
            }
        }
        int n;
        if (peeked == NOTHING) {
            n = in.read(b, off, len);
        } else {
            int first = take();
            if (first < 0) {
                return -1;
            }
            b[off] = (byte) first;
            n = 1;
        }
        if (blocks) {
            if (n < 0) {
                throw new EOFException();
            }
            left -= n;
        }
        return n;
    }

    public int available() throws IOException {
        return blocks ? remaining() : in.available() + (peeked >= 0 ? 1 : 0);
    }

    public void close() throws IOException {
        in.close();
    }
}
