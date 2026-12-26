package java.util.zip;

public class Deflater {
    public static final int DEFLATED = 8;
    public static final int NO_COMPRESSION = 0;
    public static final int BEST_SPEED = 1;
    public static final int BEST_COMPRESSION = 9;
    public static final int DEFAULT_COMPRESSION = -1;
    public static final int FILTERED = 1;
    public static final int HUFFMAN_ONLY = 2;
    public static final int DEFAULT_STRATEGY = 0;

    private static final byte[] NOTHING = {};

    private final boolean nowrap;
    private int level;
    /** The native encoder; 0 once ended. */
    private long handle;
    private byte[] input = NOTHING;
    private int position;
    private int limit;
    private boolean finish;
    private boolean finished;
    private long totalIn;
    private long totalOut;
    private int adler = 1;

    public Deflater() {
        this(DEFAULT_COMPRESSION, false);
    }

    public Deflater(int level) {
        this(level, false);
    }

    public Deflater(int level, boolean nowrap) {
        this.level = checked(level);
        this.nowrap = nowrap;
        handle = open(level, nowrap);
    }

    private static int checked(int level) {
        if (level < DEFAULT_COMPRESSION || level > BEST_COMPRESSION) {
            throw new IllegalArgumentException("invalid compression level");
        }
        return level;
    }

    private static native long open(int level, boolean nowrap);

    private static native void close(long handle);

    /**
     * The bytes produced; {@code progress} receives the bytes consumed and whether the stream ended, and holds the
     * checksum of the input.
     */
    private static native int deflate(long handle, byte[] in, int inOff, int inLen, byte[] out, int off, int len,
            boolean finish, int[] progress);

    private void checkOpen() {
        if (handle == 0) {
            throw new NullPointerException("Deflater has been closed");
        }
    }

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

    /** Only a hint, and the output is valid whatever it is. */
    public synchronized void setStrategy(int strategy) {
        if (strategy < DEFAULT_STRATEGY || strategy > HUFFMAN_ONLY) {
            throw new IllegalArgumentException();
        }
    }

    /** Once data has gone in, takes effect with the next {@link #reset}. */
    public synchronized void setLevel(int level) {
        boolean changed = checked(level) != this.level;
        this.level = level;
        if (changed && handle != 0 && totalIn == 0 && totalOut == 0) {
            reopen();
        }
    }

    private void reopen() {
        close(handle);
        handle = open(level, nowrap);
    }

    public synchronized boolean needsInput() {
        return position == limit;
    }

    public synchronized void finish() {
        finish = true;
    }

    public synchronized boolean finished() {
        return finished;
    }

    public int deflate(byte[] out) {
        return deflate(out, 0, out.length);
    }

    public synchronized int deflate(byte[] out, int off, int len) {
        if (off < 0 || len < 0 || off > out.length - len) {
            throw new ArrayIndexOutOfBoundsException();
        }
        checkOpen();
        if (finished || len == 0) {
            return 0;
        }
        int[] progress = {0, 0, adler};
        int produced = deflate(handle, input, position, limit - position, out, off, len, finish, progress);
        position += progress[0];
        finished = progress[1] != 0;
        adler = progress[2];
        totalIn += progress[0];
        totalOut += produced;
        return produced;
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
        reopen();
        setInput(NOTHING);
        finish = false;
        finished = false;
        totalIn = 0;
        totalOut = 0;
        adler = 1;
    }

    public synchronized void end() {
        if (handle != 0) {
            close(handle);
            handle = 0;
            setInput(NOTHING);
        }
    }

    protected void finalize() {
        end();
    }
}
