package java.io;

public class PipedReader extends Reader {
    final PipeBuffer pipe;

    public PipedReader() {
        this(1024);
    }

    public PipedReader(int size) {
        pipe = new PipeBuffer(size);
    }

    public PipedReader(PipedWriter from) throws IOException {
        this(from, 1024);
    }

    public PipedReader(PipedWriter from, int size) throws IOException {
        this(size);
        connect(from);
    }

    public void connect(PipedWriter from) throws IOException {
        from.connect(this);
    }

    public int read() throws IOException {
        return pipe.read();
    }

    public int read(char[] out, int off, int len) throws IOException {
        if (off < 0 || len < 0 || off > out.length - len) {
            throw new IndexOutOfBoundsException();
        }
        if (len == 0) {
            return 0;
        }
        int c = pipe.read();
        if (c < 0) {
            return -1;
        }
        int n = 0;
        out[off + n++] = (char) c;
        while (n < len && pipe.available() > 0) {
            out[off + n++] = (char) pipe.read();
        }
        return n;
    }

    public boolean ready() throws IOException {
        return pipe.ready();
    }

    public void close() throws IOException {
        pipe.closeReader();
    }
}
