package java.io;

import java.util.Vector;

/** An open file: its whole contents plus the position every stream on the descriptor shares. */
public final class FileDescriptor {
    public static final FileDescriptor in = new FileDescriptor(null, true);
    public static final FileDescriptor out = new FileDescriptor(null, true);
    public static final FileDescriptor err = new FileDescriptor(null, true);

    /** Bulk writes up to this file size reach the filesystem at once; larger files wait for a sync. */
    private static final int WRITE_THROUGH = 65536;

    /** Descriptors holding writes the filesystem has not seen. */
    private static final Vector UNSYNCED = new Vector();

    private final String path;
    private boolean open;
    private byte[] data = new byte[0];
    private int count;
    private int pos;
    private boolean append;
    private boolean dirty;

    public FileDescriptor() {
        this(null, false);
    }

    private FileDescriptor(String path, boolean open) {
        this.path = path;
        this.open = open;
    }

    static FileDescriptor openForRead(String name) throws FileNotFoundException {
        String p = Host.resolve(name);
        syncPath(new File(p).getPath());
        FileDescriptor fd = new FileDescriptor(p, true);
        fd.load(name);
        return fd;
    }

    static FileDescriptor openForWrite(String name, boolean keep, boolean append)
            throws FileNotFoundException {
        String p = Host.resolve(name);
        syncPath(new File(p).getPath());
        if (new File(p).isDirectory()) {
            throw new FileNotFoundException(name + " (Is a directory)");
        }
        FileDescriptor fd = new FileDescriptor(p, true);
        fd.append = append;
        if (keep && Host.exists(p)) {
            fd.load(name);
            return fd;
        }
        try {
            Host.write(p, fd.data, 0);
        } catch (IOException e) {
            throw new FileNotFoundException(name + " (" + e.getMessage() + ")");
        }
        return fd;
    }

    private void load(String name) throws FileNotFoundException {
        data = Host.read(name);
        count = data.length;
    }

    static void syncPath(String path) {
        synchronized (UNSYNCED) {
            for (int i = UNSYNCED.size() - 1; i >= 0; i--) {
                FileDescriptor fd = (FileDescriptor) UNSYNCED.elementAt(i);
                if (new File(fd.path).getPath().equals(path)) {
                    try {
                        fd.flush();
                    } catch (IOException e) {
                        // The writer hears about it from its own sync or close.
                    }
                }
            }
        }
    }

    public boolean valid() {
        return open;
    }

    public void sync() throws IOException {
        if (!open) {
            throw new SyncFailedException("sync failed");
        }
        flush();
    }

    private void flush() throws IOException {
        synchronized (UNSYNCED) {
            if (dirty) {
                Host.write(path, data, count);
                dirty = false;
                UNSYNCED.removeElement(this);
            }
        }
    }

    boolean isConsole() {
        return path == null;
    }

    void close() throws IOException {
        if (open && !isConsole()) {
            open = false;
            flush();
        }
    }

    void checkOpen() throws IOException {
        if (!open) {
            Host.fail("Stream Closed");
        }
    }

    int position() {
        return pos;
    }

    int length() {
        return count;
    }

    int remaining() {
        return Math.max(0, count - pos);
    }

    void seek(int to) {
        pos = to;
    }

    int read() throws IOException {
        checkOpen();
        return pos < count ? data[pos++] & 0xff : -1;
    }

    int read(byte[] b, int off, int len) throws IOException {
        checkOpen();
        if (off < 0 || len < 0 || len > b.length - off) {
            Host.badRange(off, len, b.length);
        }
        if (len == 0) {
            return 0;
        }
        if (pos >= count) {
            return -1;
        }
        int n = Math.min(len, count - pos);
        System.arraycopy(data, pos, b, off, n);
        pos += n;
        return n;
    }

    private void prepareWrite(int len) throws IOException {
        checkOpen();
        if (append) {
            pos = count;
        }
        int end = pos + len;
        if (end < 0) {
            throw new IOException("File too large");
        }
        reserve(end);
    }

    private void reserve(int capacity) {
        if (capacity > data.length) {
            byte[] grown = new byte[Math.max(Math.max(32, data.length * 2), capacity)];
            System.arraycopy(data, 0, grown, 0, count);
            data = grown;
        }
    }

    private void wrote(int len) {
        pos += len;
        count = Math.max(count, pos);
        touch();
    }

    private void touch() {
        if (!dirty) {
            dirty = true;
            UNSYNCED.addElement(this);
        }
    }

    void write(int b) throws IOException {
        if (isConsole()) {
            write(new byte[] {(byte) b}, 0, 1);
            return;
        }
        prepareWrite(1);
        data[pos] = (byte) b;
        wrote(1);
    }

    void write(byte[] b, int off, int len) throws IOException {
        if (off < 0 || len < 0 || len > b.length - off) {
            Host.badRange(off, len, b.length);
        }
        if (isConsole()) {
            checkOpen();
            Host.print(new String(b, off, len));
            return;
        }
        prepareWrite(len);
        System.arraycopy(b, off, data, pos, len);
        wrote(len);
        if (count <= WRITE_THROUGH) {
            flush();
        }
    }

    void setLength(int length) throws IOException {
        checkOpen();
        reserve(length);
        for (int i = length; i < count; i++) {
            data[i] = 0;
        }
        count = length;
        pos = Math.min(pos, count);
        touch();
        flush();
    }
}
