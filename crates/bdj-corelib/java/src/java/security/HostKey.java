package java.security;

import java.io.IOException;
import java.util.Arrays;

/** A key of the runtime's own, which is its encoding with the numbers read out. */
abstract class HostKey implements Key {
    private final String algorithm;
    private final byte[] encoded;

    HostKey(String algorithm, byte[] encoded) {
        this.algorithm = algorithm;
        this.encoded = encoded;
    }

    /** The SubjectPublicKeyInfo of X.509. */
    static byte[] encodePublic(byte[] algorithm, byte[] key) {
        return Der.encode(Der.SEQUENCE, new byte[][] {algorithm, Der.encodeBits(key)});
    }

    /** The PrivateKeyInfo of PKCS #8. */
    static byte[] encodePrivate(byte[] algorithm, byte[] key) {
        return Der.encode(Der.SEQUENCE, new byte[][] {{2, 1, 0}, algorithm, Der.encode(Der.OCTET_STRING, key)});
    }

    /** The parameters of the algorithm identifier, or null; fails unless the identifier is {@code oid}. */
    static Der parameters(Der identifier, String oid) throws IOException {
        String found = identifier.next(Der.OID).oid();
        if (!found.equals(oid)) {
            throw new IOException("key is for algorithm " + found);
        }
        return identifier.more() ? identifier.next() : null;
    }

    public String getAlgorithm() {
        return algorithm;
    }

    public String getFormat() {
        return this instanceof PublicKey ? "X.509" : "PKCS#8";
    }

    public byte[] getEncoded() {
        byte[] out = new byte[encoded.length];
        System.arraycopy(encoded, 0, out, 0, out.length);
        return out;
    }

    public boolean equals(Object other) {
        return other instanceof Key && getFormat().equals(((Key) other).getFormat())
                && Arrays.equals(encoded, ((Key) other).getEncoded());
    }

    public int hashCode() {
        int hash = 0;
        for (int i = 0; i < encoded.length; i++) {
            hash = 31 * hash + encoded[i];
        }
        return hash;
    }
}
