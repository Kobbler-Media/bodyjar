package java.util.zip;

public class CRC32 implements Checksum {
    private int crc;

    private static native int update(int crc, byte[] b, int off, int len);

    public void update(int b) {
        crc = update(crc, new byte[] {(byte) b}, 0, 1);
    }

    public void update(byte[] b) {
        update(b, 0, b.length);
    }

    public void update(byte[] b, int off, int len) {
        if (off < 0 || len < 0 || off > b.length - len) {
            throw new ArrayIndexOutOfBoundsException();
        }
        crc = update(crc, b, off, len);
    }

    public long getValue() {
        return crc & 0xffffffffL;
    }

    public void reset() {
        crc = 0;
    }
}
