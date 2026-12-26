package java.util.zip;

import java.util.Calendar;
import java.util.Date;

public class ZipEntry implements ZipConstants, Cloneable {
    public static final int STORED = 0;
    public static final int DEFLATED = 8;

    private final String name;
    private long size = -1;
    private long compressedSize = -1;
    private long crc = -1;
    private int method = -1;
    private byte[] extra;
    private String comment;
    /** Milliseconds, or -1 when unset. */
    private long time = -1;
    /** Where the local header starts, for a ZipFile's entry. */
    long offset;
    /** Whether its sizes were written after its content. */
    boolean sizesFollow;

    public ZipEntry(String name) {
        if (name.length() > 0xffff) {
            throw new IllegalArgumentException("entry name too long");
        }
        this.name = name;
    }

    public ZipEntry(ZipEntry e) {
        name = e.name;
        size = e.size;
        compressedSize = e.compressedSize;
        crc = e.crc;
        method = e.method;
        extra = e.extra;
        comment = e.comment;
        time = e.time;
        offset = e.offset;
    }

    public String getName() {
        return name;
    }

    public boolean isDirectory() {
        return name.endsWith("/");
    }

    public void setTime(long time) {
        this.time = time;
    }

    public long getTime() {
        return time;
    }

    void setDosTime(int date, int clock) {
        Calendar c = Calendar.getInstance();
        c.clear();
        c.set((date >> 9 & 0x7f) + 1980, (date >> 5 & 0x0f) - 1, date & 0x1f, clock >> 11 & 0x1f, clock >> 5 & 0x3f,
                (clock & 0x1f) * 2);
        time = c.getTime().getTime();
    }

    /** The local time as MS-DOS has it, the date in the upper half; it starts with 1980. */
    int dosTime() {
        Calendar c = Calendar.getInstance();
        c.setTime(new Date(time));
        int year = c.get(Calendar.YEAR) - 1980;
        if (year < 0) {
            return 1 << 21 | 1 << 16;
        }
        return year << 25 | c.get(Calendar.MONTH) + 1 << 21 | c.get(Calendar.DATE) << 16
                | c.get(Calendar.HOUR_OF_DAY) << 11 | c.get(Calendar.MINUTE) << 5 | c.get(Calendar.SECOND) >> 1;
    }

    public void setSize(long size) {
        if (size < 0) {
            throw new IllegalArgumentException("invalid entry size");
        }
        this.size = size;
    }

    public long getSize() {
        return size;
    }

    public void setCompressedSize(long size) {
        compressedSize = size;
    }

    public long getCompressedSize() {
        return compressedSize;
    }

    public void setCrc(long crc) {
        if (crc < 0 || crc > 0xffffffffL) {
            throw new IllegalArgumentException("invalid entry crc-32");
        }
        this.crc = crc;
    }

    public long getCrc() {
        return crc;
    }

    public void setMethod(int method) {
        if (method != STORED && method != DEFLATED) {
            throw new IllegalArgumentException("invalid compression method");
        }
        this.method = method;
    }

    public int getMethod() {
        return method;
    }

    public void setExtra(byte[] extra) {
        if (extra != null && extra.length > 0xffff) {
            throw new IllegalArgumentException("invalid extra field length");
        }
        this.extra = extra;
    }

    public byte[] getExtra() {
        return extra;
    }

    public void setComment(String comment) {
        this.comment = comment;
    }

    public String getComment() {
        return comment;
    }

    public String toString() {
        return name;
    }

    public int hashCode() {
        return name.hashCode();
    }

    public Object clone() {
        return super.clone();
    }
}
