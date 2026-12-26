package java.io;

/**
 * What a pipe holds between its two ends. Waits are cut into slices, so that an end whose thread has gone is noticed.
 */
final class PipeBuffer {
    private static final int SLICE = 1000;

    private final char[] ring;
    private int start;
    private int count;
    boolean connected;
    private boolean writerClosed;
    private boolean readerClosed;
    private Thread reader;
    private Thread writer;

    PipeBuffer(int size) {
        if (size <= 0) {
            throw new IllegalArgumentException("Pipe Size <= 0");
        }
        ring = new char[size];
    }

    synchronized void connect() throws IOException {
        if (connected) {
            throw new IOException("Already connected");
        }
        connected = true;
    }

    private void check() throws IOException {
        if (!connected) {
            throw new IOException("Pipe not connected");
        }
    }

    private void pause() throws IOException {
        notifyAll();
        try {
            wait(SLICE);
        } catch (Exception interrupted) {
            throw new InterruptedIOException();
        }
    }

    synchronized void write(char c) throws IOException {
        check();
        writer = Thread.currentThread();
        while (true) {
            if (writerClosed || readerClosed) {
                throw new IOException("Pipe closed");
            }
            if (reader != null && !reader.isAlive()) {
                throw new IOException("Read end dead");
            }
            if (count < ring.length) {
                break;
            }
            pause();
        }
        ring[(start + count++) % ring.length] = c;
    }

    /** The next one, or -1 once the writer has closed its end. */
    synchronized int read() throws IOException {
        check();
        reader = Thread.currentThread();
        while (true) {
            if (readerClosed) {
                throw new IOException("Pipe closed");
            }
            if (count > 0) {
                break;
            }
            if (writerClosed) {
                return -1;
            }
            if (writer != null && !writer.isAlive()) {
                throw new IOException("Write end dead");
            }
            pause();
        }
        char c = ring[start];
        start = (start + 1) % ring.length;
        if (count-- == ring.length) {
            notifyAll();
        }
        return c;
    }

    synchronized int available() {
        return readerClosed ? 0 : count;
    }

    synchronized boolean ready() throws IOException {
        check();
        if (readerClosed) {
            throw new IOException("Pipe closed");
        }
        return count > 0;
    }

    synchronized void flush() {
        notifyAll();
    }

    synchronized void closeWriter() {
        writerClosed = true;
        notifyAll();
    }

    synchronized void closeReader() {
        readerClosed = true;
        count = 0;
        notifyAll();
    }
}
