package java.security;

public abstract class MessageDigestSpi {
    protected int engineGetDigestLength() {
        return 0;
    }

    protected abstract void engineUpdate(byte input);

    protected abstract void engineUpdate(byte[] input, int offset, int len);

    protected abstract byte[] engineDigest();

    protected int engineDigest(byte[] buf, int offset, int len) throws DigestException {
        int size = engineGetDigestLength();
        if (len < size) {
            throw new DigestException("Length must be at least " + size);
        }
        if (buf.length - offset < len) {
            throw new DigestException("insufficient space in the output buffer to store the digest");
        }
        System.arraycopy(engineDigest(), 0, buf, offset, size);
        return size;
    }

    protected abstract void engineReset();

    public Object clone() {
        return super.clone();
    }
}
