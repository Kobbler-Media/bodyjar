package java.io;

public class PipedOutputStream extends OutputStream {
    private PipedInputStream to;

    public PipedOutputStream() {}

    public PipedOutputStream(PipedInputStream to) throws IOException {
        connect(to);
    }

    public synchronized void connect(PipedInputStream to) throws IOException {
        if (to == null) {
            throw new NullPointerException();
        }
        if (this.to != null) {
            throw new IOException("Already connected");
        }
        to.pipe.connect();
        this.to = to;
    }

    public void write(int b) throws IOException {
        if (to == null) {
            throw new IOException("Pipe not connected");
        }
        to.receive(b);
    }

    public void write(byte[] in, int off, int len) throws IOException {
        if (to == null) {
            throw new IOException("Pipe not connected");
        }
        if (off < 0 || len < 0 || off > in.length - len) {
            throw new IndexOutOfBoundsException();
        }
        for (int i = 0; i < len; i++) {
            to.receive(in[off + i]);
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
