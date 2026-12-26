package java.util.zip;

import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.PushbackInputStream;

public class ZipInputStream extends InflaterInputStream implements ZipConstants {
    private final CRC32 crc = new CRC32();
    private ZipEntry entry;
    private boolean sizesFollow;
    private boolean entryEnd;
    /** Bytes of a stored entry still to come. */
    private long remaining;

    public ZipInputStream(InputStream in) {
        super(new PushbackInputStream(in, 512), new Inflater(true), 512, true);
    }

    private void readFully(byte[] b, int len) throws IOException {
        for (int got = 0; got < len;) {
            int n = in.read(b, got, len - got);
            if (n == -1) {
                throw new EOFException();
            }
            got += n;
        }
    }

    public ZipEntry getNextEntry() throws IOException {
        checkOpen();
        if (entry != null) {
            closeEntry();
        }
        crc.reset();
        inf.reset();
        entryEnd = false;
        byte[] header = new byte[LOCHDR];
        try {
            readFully(header, header.length);
        } catch (EOFException e) {
            return null;
        }
        if (Fields.u4(header, 0) != LOCSIG) {
            return null;
        }
        int flags = Fields.u2(header, 6);
        if ((flags & Fields.ENCRYPTED) != 0) {
            throw new ZipException("encrypted ZIP entry not supported");
        }
        int nameLength = Fields.u2(header, 26);
        byte[] name = new byte[nameLength];
        readFully(name, nameLength);
        ZipEntry e = createZipEntry(Fields.text(name, 0, nameLength));
        e.setMethod(Fields.u2(header, 8));
        e.setDosTime(Fields.u2(header, 12), Fields.u2(header, 10));
        sizesFollow = (flags & Fields.SIZES_FOLLOW) != 0;
        if (!sizesFollow) {
            e.setCrc(Fields.u4(header, 14));
            e.setCompressedSize(Fields.u4(header, 18));
            e.setSize(Fields.u4(header, 22));
        } else if (e.getMethod() != ZipEntry.DEFLATED) {
            throw new ZipException("only DEFLATED entries can have EXT descriptor");
        }
        byte[] extra = new byte[Fields.u2(header, 28)];
        readFully(extra, extra.length);
        e.setExtra(extra.length == 0 ? null : extra);
        remaining = e.getMethod() == ZipEntry.STORED ? e.getSize() : 0;
        entry = e;
        return e;
    }

    protected ZipEntry createZipEntry(String name) {
        return new ZipEntry(name);
    }

    public void closeEntry() throws IOException {
        checkOpen();
        byte[] scratch = new byte[512];
        while (read(scratch, 0, scratch.length) != -1) {
            continue;
        }
        entryEnd = true;
    }

    public int available() throws IOException {
        checkOpen();
        return entryEnd ? 0 : 1;
    }

    public int read(byte[] b, int off, int n) throws IOException {
        checkOpen();
        if (off < 0 || n < 0 || n > b.length - off) {
            throw new IndexOutOfBoundsException();
        }
        if (n == 0) {
            return 0;
        }
        if (entry == null) {
            return -1;
        }
        int got;
        if (entry.getMethod() == ZipEntry.DEFLATED) {
            got = super.read(b, off, n);
            if (got == -1) {
                finishDeflated();
            }
        } else {
            got = remaining == 0 ? -1 : in.read(b, off, (int) Math.min(n, remaining));
            if (got == -1 && remaining > 0) {
                throw new ZipException("unexpected EOF");
            }
            remaining -= Math.max(got, 0);
        }
        if (got == -1) {
            checkCrc();
            entryEnd = true;
            entry = null;
        } else {
            crc.update(b, off, got);
        }
        return got;
    }

    private void finishDeflated() throws IOException {
        int unread = inf.getRemaining();
        if (unread > 0) {
            ((PushbackInputStream) in).unread(buf, len - unread, unread);
        }
        if (sizesFollow) {
            byte[] sizes = new byte[16];
            readFully(sizes, 4);
            if (Fields.u4(sizes, 0) == EXTSIG) {
                readFully(sizes, 12);
            } else {
                byte[] rest = new byte[8];
                readFully(rest, 8);
                System.arraycopy(rest, 0, sizes, 4, 8);
            }
            entry.setCrc(Fields.u4(sizes, 0));
            entry.setCompressedSize(Fields.u4(sizes, 4));
            entry.setSize(Fields.u4(sizes, 8));
        }
        if (entry.getSize() != inf.getBytesWritten()) {
            throw new ZipException("invalid entry size (expected " + entry.getSize() + " but got "
                    + inf.getBytesWritten() + " bytes)");
        }
    }

    private void checkCrc() throws ZipException {
        if (entry.getCrc() != crc.getValue()) {
            throw new ZipException("invalid entry CRC (expected 0x" + Long.toHexString(entry.getCrc()) + " but got 0x"
                    + Long.toHexString(crc.getValue()) + ")");
        }
    }
}
