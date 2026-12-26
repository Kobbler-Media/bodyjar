package java.util.zip;

public class Inflater {
    private static final byte[] NOTHING = {};

    private final boolean nowrap;
    /** The native decoder; 0 once ended. */
    private long handle;
    private byte[] input = NOTHING;
    private int position;
    private int limit;
    private boolean finished;
    private long totalIn;
    private long totalOut;
    private int adler = 1;

    public Inflater() {
        this(false);
    }

    public Inflater(boolean nowrap) {
        this.nowrap = nowrap;
        handle = open(nowrap);
    }

    private static native long open(boolean nowrap);

    private static native void close(long handle);

    /**
     * The bytes produced; {@code progress} receives the bytes consumed and whether the stream ended, and
     * holds the checksum of the output.
     */
    private static native int inflate(long handle, byte[] in, int inOff, int inLen, byte[] out, int off, int len,
            int[] progress) throws DataFormatException;

    public void setInput(byte[] b) {
        setInput(b, 0, b.length);
    }

    public synchronized void setInput(byte[] b, int off, int len) {
        if (off < 0 || len < 0 || off > b.length - len) {
            throw new ArrayIndexOutOfBoundsException();
        }
        input = b;
        position = off;
        limit = off + len;
    }

    public int inflate(byte[] out) throws DataFormatException {
        return inflate(out, 0, out.length);
    }

    public synchronized int inflate(byte[] out, int off, int len) throws DataFormatException {
        if (off < 0 || len < 0 || off > out.length - len) {
            throw new ArrayIndexOutOfBoundsException();
        }
        checkOpen();
        if (finished || len == 0) {
            return 0;
        }
        int[] progress = {0, 0, adler};
        int produced = inflate(handle, input, position, limit - position, out, off, len, progress);
        position += progress[0];
        finished = progress[1] != 0;
        adler = progress[2];
        totalIn += progress[0];
        totalOut += produced;
        return produced;
    }

    private void checkOpen() {
        if (handle == 0) {
            throw new NullPointerException("Inflater has been closed");
        }
    }

    public synchronized int getRemaining() {
        return limit - position;
    }

    public synchronized boolean needsInput() {
        return position == limit;
    }

    /** Preset dictionaries are unsupported: a stream that needs one fails to inflate. */
    public boolean needsDictionary() {
        return false;
    }

    public synchronized boolean finished() {
        return finished;
    }

    public synchronized int getAdler() {
        checkOpen();
        return adler;
    }

    public int getTotalIn() {
        return (int) getBytesRead();
    }

    public int getTotalOut() {
        return (int) getBytesWritten();
    }

    public synchronized long getBytesRead() {
        checkOpen();
        return totalIn;
    }

    public synchronized long getBytesWritten() {
        checkOpen();
        return totalOut;
    }

    public synchronized void reset() {
        checkOpen();
        close(handle);
        handle = open(nowrap);
        setInput(NOTHING);
        finished = false;
        totalIn = 0;
        totalOut = 0;
        adler = 1;
    }

    public synchronized void end() {
        if (handle != 0) {
            close(handle);
            handle = 0;
            input = NOTHING;
            position = 0;
            limit = 0;
        }
    }

    protected void finalize() {
        end();
    }
}
