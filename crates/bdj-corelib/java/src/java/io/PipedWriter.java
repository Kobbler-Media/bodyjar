package java.io;

public class PipedWriter extends Writer {
    private PipedReader to;

    public PipedWriter() {}

    public PipedWriter(PipedReader to) throws IOException {
        connect(to);
    }

    public synchronized void connect(PipedReader to) throws IOException {
        if (to == null) {
            throw new NullPointerException();
        }
        if (this.to != null) {
            throw new IOException("Already connected");
        }
        to.pipe.connect();
        this.to = to;
    }

    public void write(int c) throws IOException {
        if (to == null) {
            throw new IOException("Pipe not connected");
        }
        to.pipe.write((char) c);
    }

    public void write(char[] in, int off, int len) throws IOException {
        if (off < 0 || len < 0 || off > in.length - len) {
            throw new IndexOutOfBoundsException();
        }
        for (int i = 0; i < len; i++) {
            write(in[off + i]);
        }
    }

    public void flush() throws IOException {
        if (to != null) {
            to.pipe.flush();
        }
    }

    public void close() throws IOException {
        if (to != null) {
            to.pipe.closeWriter();
        }
    }
}
