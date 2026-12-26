package java.io;

public class FileOutputStream extends OutputStream {
    private final FileDescriptor fd;

    public FileOutputStream(String name) throws FileNotFoundException {
        this(name, false);
    }

    public FileOutputStream(String name, boolean append) throws FileNotFoundException {
        fd = FileDescriptor.openForWrite(name, append, append);
    }

    public FileOutputStream(File file) throws FileNotFoundException {
        this(file.getPath(), false);
    }

    public FileOutputStream(File file, boolean append) throws FileNotFoundException {
        this(file.getPath(), append);
    }

    public FileOutputStream(FileDescriptor fd) {
        if (fd == null) {
            throw new NullPointerException();
        }
        this.fd = fd;
    }

    public final FileDescriptor getFD() throws IOException {
        return fd;
    }

    public void write(int b) throws IOException {
        fd.write(b);
    }

    public void write(byte[] b, int off, int len) throws IOException {
        fd.write(b, off, len);
    }

    public void flush() throws IOException {
        fd.sync();
    }

    public void close() throws IOException {
        fd.close();
    }
}
