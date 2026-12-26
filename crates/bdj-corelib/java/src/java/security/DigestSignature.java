package java.security;

/** Signs or verifies the digest of the data it is given. */
abstract class DigestSignature extends Signature {
    private final MessageDigest digest;

    DigestSignature(String algorithm, String digestName) throws NoSuchAlgorithmException {
        super(algorithm);
        digest = MessageDigest.getInstance(digestName);
    }

    /** The digest of everything since the last call or {@link #restart}. */
    final byte[] finish() {
        return digest.digest();
    }

    final void restart() {
        digest.reset();
    }

    protected void engineUpdate(byte b) {
        digest.update(b);
    }

    protected void engineUpdate(byte[] b, int off, int len) {
        digest.update(b, off, len);
    }

    protected void engineSetParameter(String param, Object value) {
        throw new UnsupportedOperationException("no parameters accepted");
    }

    protected Object engineGetParameter(String param) {
        throw new UnsupportedOperationException("no parameters accepted");
    }

    protected AlgorithmParameters engineGetParameters() {
        return null;
    }
}
