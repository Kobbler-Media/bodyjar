package java.security;

/** The host's own random numbers; a seed cannot improve them. */
final class HostRandom extends SecureRandomSpi {
    static native void fill(byte[] bytes);

    static byte[] bytes(int count) {
        byte[] out = new byte[count];
        fill(out);
        return out;
    }

    protected void engineSetSeed(byte[] seed) {}

    protected void engineNextBytes(byte[] bytes) {
        fill(bytes);
    }

    protected byte[] engineGenerateSeed(int numBytes) {
        return bytes(numBytes);
    }
}
