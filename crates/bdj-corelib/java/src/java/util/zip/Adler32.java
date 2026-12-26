package java.util.zip;

public class Adler32 implements Checksum {
    private int sum = 1;

    public Adler32() {}

    private static native int update(int sum, byte[] b, int off, int len);

    public void update(int b) {
        sum = update(sum, new byte[] {(byte) b}, 0, 1);
    }

    public void update(byte[] b) {
        update(b, 0, b.length);
    }

    public void update(byte[] b, int off, int len) {
        if (off < 0 || len < 0 || off > b.length - len) {
            throw new ArrayIndexOutOfBoundsException();
        }
        sum = update(sum, b, off, len);
    }

    public long getValue() {
        return sum & 0xffffffffL;
    }

    public void reset() {
        sum = 1;
    }
}
