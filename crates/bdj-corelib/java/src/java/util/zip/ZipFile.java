package java.util.zip;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.util.Enumeration;
import java.util.Hashtable;
import java.util.NoSuchElementException;
import java.util.Vector;

public class ZipFile implements ZipConstants {
    public static final int OPEN_READ = 1;
    public static final int OPEN_DELETE = 4;

    private final String name;
    private final RandomAccessFile file;
    private final Vector entries = new Vector();
    private final Hashtable byName = new Hashtable();
    private final File deleteOnClose;
    private boolean closed;

    public ZipFile(String name) throws IOException {
        this(new File(name), OPEN_READ);
    }

    public ZipFile(File file) throws ZipException, IOException {
        this(file, OPEN_READ);
    }

    public ZipFile(File file, int mode) throws IOException {
        if ((mode & OPEN_READ) == 0 || (mode & ~(OPEN_READ | OPEN_DELETE)) != 0) {
            throw new IllegalArgumentException("Illegal mode: 0x" + Integer.toHexString(mode));
        }
        name = file.getPath();
        this.file = new RandomAccessFile(file, "r");
        deleteOnClose = (mode & OPEN_DELETE) == 0 ? null : file;
        try {
            readDirectory();
        } catch (IOException e) {
            this.file.close();
            throw e;
        }
    }

    private void readDirectory() throws IOException {
        long length = file.length();
        int tailLength = (int) Math.min(length, ENDHDR + 0xffff);
        byte[] tail = new byte[tailLength];
        file.seek(length - tailLength);
        file.readFully(tail);
        int end = tailLength - ENDHDR;
        while (end >= 0 && !(Fields.u4(tail, end) == ENDSIG
                && end + ENDHDR + Fields.u2(tail, end + 20) <= tailLength)) {
            end--;
        }
        if (end < 0) {
            throw new ZipException(length == 0 ? "zip file is empty" : "zip END header not found");
        }
        int count = Fields.u2(tail, end + 10);
        long size = Fields.u4(tail, end + 12);
        long endOffset = length - tailLength + end;
        // A prefix before the archive shifts every recorded offset.
        long start = endOffset - size;
        long shift = start - Fields.u4(tail, end + 16);
        if (start < 0 || shift < 0) {
            throw new ZipException("invalid END header (bad central directory size)");
        }
        byte[] directory = new byte[(int) size];
        file.seek(start);
        file.readFully(directory);
        int at = 0;
        for (int i = 0; i < count; i++) {
            at = readEntry(directory, at, shift);
        }
    }

    private int readEntry(byte[] d, int at, long shift) throws IOException {
        if (at + CENHDR > d.length || Fields.u4(d, at) != CENSIG) {
            throw new ZipException("invalid CEN header (bad signature)");
        }
        int nameLength = Fields.u2(d, at + 28);
        int extraLength = Fields.u2(d, at + 30);
        int commentLength = Fields.u2(d, at + 32);
        int text = at + CENHDR;
        int next = text + nameLength + extraLength + commentLength;
        if (next > d.length) {
            throw new ZipException("invalid CEN header (bad header size)");
        }
        if ((Fields.u2(d, at + 8) & Fields.ENCRYPTED) != 0) {
            throw new ZipException("invalid CEN header (encrypted entry)");
        }
        int method = Fields.u2(d, at + 10);
        if (method != ZipEntry.STORED && method != ZipEntry.DEFLATED) {
            throw new ZipException("invalid CEN header (bad compression method: " + method + ")");
        }
        ZipEntry e = newEntry(Fields.text(d, text, nameLength));
        e.setMethod(method);
        e.setDosTime(Fields.u2(d, at + 14), Fields.u2(d, at + 12));
        e.setCrc(Fields.u4(d, at + 16));
        e.setCompressedSize(Fields.u4(d, at + 20));
        e.setSize(Fields.u4(d, at + 24));
        e.setExtra(Fields.slice(d, text + nameLength, extraLength));
        if (commentLength > 0) {
            e.setComment(Fields.text(d, text + nameLength + extraLength, commentLength));
        }
        e.offset = Fields.u4(d, at + 42) + shift;
        entries.addElement(e);
        byName.put(e.getName(), e);
        return next;
    }

    /** JarFile makes JarEntry objects. */
    protected ZipEntry newEntry(String name) {
        return new ZipEntry(name);
    }

    private void checkOpen() {
        if (closed) {
            throw new IllegalStateException("zip file closed");
        }
    }

    private ZipEntry find(String name) {
        ZipEntry e = (ZipEntry) byName.get(name);
        return e == null ? (ZipEntry) byName.get(name + "/") : e;
    }

    public ZipEntry getEntry(String name) {
        checkOpen();
        ZipEntry e = find(name);
        return e == null ? null : (ZipEntry) e.clone();
    }

    public synchronized InputStream getInputStream(ZipEntry entry) throws IOException {
        checkOpen();
        ZipEntry e = find(entry.getName());
        if (e == null) {
            return null;
        }
        byte[] header = new byte[LOCHDR];
        file.seek(e.offset);
        file.readFully(header);
        if (Fields.u4(header, 0) != LOCSIG) {
            throw new ZipException("ZipFile invalid LOC header (bad signature)");
        }
        long data = e.offset + LOCHDR + Fields.u2(header, 26) + Fields.u2(header, 28);
        InputStream in = new Section(data, e.getCompressedSize());
        if (e.getMethod() == ZipEntry.DEFLATED) {
            in = new InflaterInputStream(in, new Inflater(true), 4096, true);
        }
        return in;
    }

    public String getName() {
        return name;
    }

    public Enumeration entries() {
        checkOpen();
        return new Enumeration() {
            private int next;

            public boolean hasMoreElements() {
                checkOpen();
                return next < entries.size();
            }

            public Object nextElement() {
                if (!hasMoreElements()) {
                    throw new NoSuchElementException();
                }
                return ((ZipEntry) entries.elementAt(next++)).clone();
            }
        };
    }

    public int size() {
        checkOpen();
        return entries.size();
    }

    public synchronized void close() throws IOException {
        if (closed) {
            return;
        }
        closed = true;
        file.close();
        if (deleteOnClose != null) {
            deleteOnClose.delete();
        }
    }

    /** One entry's bytes in the archive. */
    private class Section extends InputStream {
        private long position;
        private final long end;
        private boolean shut;

        Section(long start, long length) {
            position = start;
            end = start + length;
        }

        public int read() throws IOException {
            byte[] one = new byte[1];
            return read(one, 0, 1) == -1 ? -1 : one[0] & 255;
        }

        public int read(byte[] b, int off, int len) throws IOException {
            if (len == 0) {
                return 0;
            }
            synchronized (ZipFile.this) {
                if (shut || closed) {
                    throw new IOException("Stream closed");
                }
                if (position >= end) {
                    return -1;
                }
                file.seek(position);
                int got = file.read(b, off, (int) Math.min(len, end - position));
                if (got > 0) {
                    position += got;
                }
                return got;
            }
        }

        public int available() {
            return (int) Math.min(end - position, Integer.MAX_VALUE);
        }

        public long skip(long n) {
            long skipped = Math.max(0, Math.min(n, end - position));
            position += skipped;
            return skipped;
        }

        public void close() {
            shut = true;
        }
    }
}
