package java.security;

public abstract class MessageDigest extends MessageDigestSpi {
    private final String algorithm;
    private Provider provider;

    protected MessageDigest(String algorithm) {
        this.algorithm = algorithm;
    }

    private static MessageDigest of(Engine engine, String algorithm) throws NoSuchAlgorithmException {
        if (!(engine.spi instanceof MessageDigest)) {
            throw new NoSuchAlgorithmException(algorithm + " MessageDigest not available");
        }
        MessageDigest found = (MessageDigest) engine.spi;
        found.provider = engine.provider;
        return found;
    }

    public static MessageDigest getInstance(String algorithm) throws NoSuchAlgorithmException {
        return of(Engine.find("MessageDigest", algorithm), algorithm);
    }

    public static MessageDigest getInstance(String algorithm, String provider)
            throws NoSuchAlgorithmException, NoSuchProviderException {
        return of(Engine.find("MessageDigest", algorithm, Engine.provider(provider)), algorithm);
    }

    public static MessageDigest getInstance(String algorithm, Provider provider) throws NoSuchAlgorithmException {
        return of(Engine.find("MessageDigest", algorithm, provider), algorithm);
    }

    public final Provider getProvider() {
        return provider;
    }

    public void update(byte input) {
        engineUpdate(input);
    }

    public void update(byte[] input) {
        engineUpdate(input, 0, input.length);
    }

    public void update(byte[] input, int offset, int len) {
        if (input == null) {
            throw new IllegalArgumentException("No input buffer given");
        }
        if (input.length - offset < len) {
            throw new IllegalArgumentException("Input buffer too short");
        }
        engineUpdate(input, offset, len);
    }

    public byte[] digest() {
        return engineDigest();
    }

    public byte[] digest(byte[] input) {
        update(input);
        return digest();
    }

    public int digest(byte[] buf, int offset, int len) throws DigestException {
        if (buf == null) {
            throw new IllegalArgumentException("No output buffer given");
        }
        if (buf.length - offset < len) {
            throw new IllegalArgumentException("Output buffer too small for specified offset and length");
        }
        return engineDigest(buf, offset, len);
    }

    public void reset() {
        engineReset();
    }

    public final String getAlgorithm() {
        return algorithm;
    }

    public final int getDigestLength() {
        return engineGetDigestLength();
    }

    public static boolean isEqual(byte[] a, byte[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        int difference = 0;
        for (int i = 0; i < a.length; i++) {
            difference |= a[i] ^ b[i];
        }
        return difference == 0;
    }

    public String toString() {
        return algorithm + " Message Digest";
    }
}
