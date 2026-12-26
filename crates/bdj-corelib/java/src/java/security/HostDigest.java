package java.security;

import java.io.ByteArrayOutputStream;

/** Collects the message; the hash itself is native. */
final class HostDigest extends MessageDigest {
    private final int length;
    private ByteArrayOutputStream message = new ByteArrayOutputStream();

    HostDigest(String algorithm, int length) {
        super(algorithm);
        this.length = length;
    }

    /** The digest's size in bytes, or 0 for an algorithm the machine lacks. */
    static native int length(String algorithm);

    private static native byte[] hash(String algorithm, byte[] message);

    protected int engineGetDigestLength() {
        return length;
    }

    protected void engineUpdate(byte input) {
        message.write(input);
    }

    protected void engineUpdate(byte[] input, int offset, int len) {
        message.write(input, offset, len);
    }

    protected byte[] engineDigest() {
        byte[] out = hash(getAlgorithm(), message.toByteArray());
        message.reset();
        return out;
    }

    protected void engineReset() {
        message.reset();
    }

    public Object clone() {
        HostDigest copy = new HostDigest(getAlgorithm(), length);
        copy.update(message.toByteArray());
        return copy;
    }
}
