package java.io;

public class FileInputStream extends InputStream {
    private final FileDescriptor fd;

    public FileInputStream(String name) throws FileNotFoundException {
        fd = FileDescriptor.openForRead(name);
    }

    public FileInputStream(File file) throws FileNotFoundException {
        this(file.getPath());
    }

    public FileInputStream(FileDescriptor fd) {
        if (fd == null) {
            throw new NullPointerException();
        }
        this.fd = fd;
    }

    public final FileDescriptor getFD() throws IOException {
        return fd;
    }

    public int read() throws IOException {
        return fd.read();
    }

    public int read(byte[] b, int off, int len) throws IOException {
        return fd.read(b, off, len);
    }

    public long skip(long n) throws IOException {
        fd.checkOpen();
        int k = (int) Math.max(0L, Math.min(n, (long) fd.remaining()));
        fd.seek(fd.position() + k);
        return k;
    }

    public int available() throws IOException {
        fd.checkOpen();
        return fd.remaining();
    }

    public void close() throws IOException {
        fd.close();
    }
}
