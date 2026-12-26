package java.io;

public class PipedInputStream extends InputStream {
    protected static final int PIPE_SIZE = 1024;

    final PipeBuffer pipe;

    public PipedInputStream() {
        this(PIPE_SIZE);
    }

    public PipedInputStream(int size) {
        pipe = new PipeBuffer(size);
    }

    public PipedInputStream(PipedOutputStream from) throws IOException {
        this(from, PIPE_SIZE);
    }

    public PipedInputStream(PipedOutputStream from, int size) throws IOException {
        this(size);
        connect(from);
    }

    public void connect(PipedOutputStream from) throws IOException {
        from.connect(this);
    }

    protected void receive(int b) throws IOException {
        pipe.write((char) (b & 0xff));
    }

    public int read() throws IOException {
        return pipe.read();
    }

    public int read(byte[] out, int off, int len) throws IOException {
        if (off < 0 || len < 0 || off > out.length - len) {
            throw new IndexOutOfBoundsException();
        }
        if (len == 0) {
            return 0;
        }
        int b = pipe.read();
        if (b < 0) {
            return -1;
        }
        int n = 0;
        out[off + n++] = (byte) b;
        while (n < len && pipe.available() > 0) {
            out[off + n++] = (byte) pipe.read();
        }
        return n;
    }

    public int available() throws IOException {
        return pipe.available();
    }

    public void close() throws IOException {
        pipe.closeReader();
    }
}
