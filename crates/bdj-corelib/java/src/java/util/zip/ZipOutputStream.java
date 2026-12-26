package java.util.zip;

import java.io.IOException;
import java.io.OutputStream;
import java.util.HashSet;
import java.util.Set;
import java.util.Vector;

public class ZipOutputStream extends DeflaterOutputStream implements ZipConstants {
    public static final int STORED = 0;
    public static final int DEFLATED = 8;

    private static final int UTF8 = 2048;

    private final Vector entries = new Vector();
    private final Set names = new HashSet();
    private final CRC32 crc = new CRC32();
    private ZipEntry entry;
    private boolean sizesFollow;
    /** Bytes given for the entry, and all those written for the archive. */
    private long size;
    private long position;
    private byte[] comment = {};
    private int method = DEFLATED;
    private boolean finished;

    public ZipOutputStream(OutputStream out) {
        super(out, new Deflater(Deflater.DEFAULT_COMPRESSION, true), 512, true);
    }

    private void put(byte[] b, int off, int len) throws IOException {
        out.write(b, off, len);
        position += len;
    }

    private void check() throws IOException {
        if (finished) {
            throw new IOException("Stream closed");
        }
    }

    public void setComment(String text) {
        byte[] bytes = text == null ? new byte[0] : Fields.bytes(text);
        if (bytes.length > 0xffff) {
            throw new IllegalArgumentException("ZIP file comment too long.");
        }
        comment = bytes;
    }

    public void setMethod(int method) {
        if (method != DEFLATED && method != STORED) {
            throw new IllegalArgumentException("invalid compression method");
        }
        this.method = method;
    }

    public void setLevel(int level) {
        def.setLevel(level);
    }

    public void putNextEntry(ZipEntry e) throws IOException {
        check();
        if (entry != null) {
            closeEntry();
        }
        if (e.getTime() == -1) {
            e.setTime(System.currentTimeMillis());
        }
        if (e.getMethod() == -1) {
            e.setMethod(method);
        }
        sizesFollow = false;
        if (e.getMethod() == DEFLATED) {
            sizesFollow = e.getSize() == -1 || e.getCompressedSize() == -1 || e.getCrc() == -1;
        } else {
            long length = e.getSize() == -1 ? e.getCompressedSize() : e.getSize();
            if (length == -1 || e.getCrc() == -1) {
                throw new ZipException("STORED entry missing size, compressed size, or crc-32");
            }
            if (e.getCompressedSize() != -1 && e.getCompressedSize() != length) {
                throw new ZipException("STORED entry where compressed != uncompressed size");
            }
            e.setSize(length);
            e.setCompressedSize(length);
        }
        if (!names.add(e.getName())) {
            throw new ZipException("duplicate entry: " + e.getName());
        }
        e.offset = position;
        crc.reset();
        size = 0;
        entry = e;
        entries.addElement(e);
        writeLocalHeader(e);
    }

    private static int flags(boolean follow) {
        return (follow ? Fields.SIZES_FOLLOW : 0) | UTF8;
    }

    private void writeLocalHeader(ZipEntry e) throws IOException {
        byte[] name = Fields.bytes(e.getName());
        byte[] extra = e.getExtra() == null ? new byte[0] : e.getExtra();
        byte[] h = new byte[LOCHDR];
        Fields.put4(h, 0, LOCSIG);
        Fields.put2(h, LOCVER, e.getMethod() == DEFLATED ? 20 : 10);
        Fields.put2(h, LOCFLG, flags(sizesFollow));
        Fields.put2(h, LOCHOW, e.getMethod());
        Fields.put4(h, LOCTIM, e.dosTime());
        if (!sizesFollow) {
            Fields.put4(h, LOCCRC, e.getCrc());
            Fields.put4(h, LOCSIZ, e.getCompressedSize());
            Fields.put4(h, LOCLEN, e.getSize());
        }
        Fields.put2(h, LOCNAM, name.length);
        Fields.put2(h, LOCEXT, extra.length);
        put(h, 0, h.length);
        put(name, 0, name.length);
        put(extra, 0, extra.length);
    }

    protected void deflate() throws IOException {
        int n = def.deflate(buf, 0, buf.length);
        if (n > 0) {
            put(buf, 0, n);
        }
    }

    public synchronized void write(byte[] b, int off, int len) throws IOException {
        check();
        if (off < 0 || len < 0 || off > b.length - len) {
            throw new IndexOutOfBoundsException();
        }
        if (len == 0) {
            return;
        }
        if (entry == null) {
            throw new ZipException("no current ZIP entry");
        }
        if (entry.getMethod() == DEFLATED) {
            super.write(b, off, len);
        } else {
            if (size + len > entry.getSize()) {
                throw new ZipException("attempt to write past end of STORED entry");
            }
            put(b, off, len);
        }
        size += len;
        crc.update(b, off, len);
    }

    public void closeEntry() throws IOException {
        check();
        if (entry == null) {
            return;
        }
        ZipEntry e = entry;
        long packed = size;
        if (e.getMethod() == DEFLATED) {
            super.finish();
            packed = def.getBytesWritten();
            def.reset();
        }
        if (!sizesFollow) {
            matches("size", e.getSize(), size);
            matches("compressed size", e.getCompressedSize(), packed);
            if (e.getCrc() != crc.getValue()) {
                throw new ZipException("invalid entry crc-32 (expected 0x" + Long.toHexString(e.getCrc()) + " but got 0x"
                        + Long.toHexString(crc.getValue()) + ")");
            }
        } else {
            e.setSize(size);
            e.setCompressedSize(packed);
            e.setCrc(crc.getValue());
            byte[] d = new byte[EXTHDR];
            Fields.put4(d, 0, EXTSIG);
            Fields.put4(d, EXTCRC, e.getCrc());
            Fields.put4(d, EXTSIZ, packed);
            Fields.put4(d, EXTLEN, size);
            put(d, 0, d.length);
        }
        e.sizesFollow = sizesFollow;
        entry = null;
    }

    private static void matches(String what, long expected, long got) throws ZipException {
        if (expected != got) {
            throw new ZipException("invalid entry " + what + " (expected " + expected + " but got " + got + " bytes)");
        }
    }

    public void finish() throws IOException {
        if (finished) {
            return;
        }
        closeEntry();
        long start = position;
        for (int i = 0; i < entries.size(); i++) {
            writeCentralHeader((ZipEntry) entries.elementAt(i));
        }
        byte[] end = new byte[ENDHDR];
        Fields.put4(end, 0, ENDSIG);
        Fields.put2(end, ENDSUB, entries.size());
        Fields.put2(end, ENDTOT, entries.size());
        Fields.put4(end, ENDSIZ, position - start);
        Fields.put4(end, ENDOFF, start);
        Fields.put2(end, ENDCOM, comment.length);
        put(end, 0, end.length);
        put(comment, 0, comment.length);
        finished = true;
    }

    private void writeCentralHeader(ZipEntry e) throws IOException {
        byte[] name = Fields.bytes(e.getName());
        byte[] extra = e.getExtra() == null ? new byte[0] : e.getExtra();
        byte[] about = e.getComment() == null ? new byte[0] : Fields.bytes(e.getComment());
        int version = e.getMethod() == DEFLATED ? 20 : 10;
        byte[] h = new byte[CENHDR];
        Fields.put4(h, 0, CENSIG);
        Fields.put2(h, CENVEM, version);
        Fields.put2(h, CENVER, version);
        Fields.put2(h, CENFLG, flags(e.sizesFollow));
        Fields.put2(h, CENHOW, e.getMethod());
        Fields.put4(h, CENTIM, e.dosTime());
        Fields.put4(h, CENCRC, e.getCrc());
        Fields.put4(h, CENSIZ, e.getCompressedSize());
        Fields.put4(h, CENLEN, e.getSize());
        Fields.put2(h, CENNAM, name.length);
        Fields.put2(h, CENEXT, extra.length);
        Fields.put2(h, CENCOM, about.length);
        Fields.put4(h, CENOFF, e.offset);
        put(h, 0, h.length);
        put(name, 0, name.length);
        put(extra, 0, extra.length);
        put(about, 0, about.length);
    }
}
