package java.security.cert;

import java.security.PublicKey;

/** A key of an algorithm no installed provider has. */
final class UnknownKey implements PublicKey {
    private final String algorithm;
    private final byte[] encoded;

    UnknownKey(String algorithm, byte[] encoded) {
        this.algorithm = algorithm;
        this.encoded = encoded;
    }

    public String getAlgorithm() {
        return algorithm;
    }

    public String getFormat() {
        return "X.509";
    }

    public byte[] getEncoded() {
        return DerCertificate.copy(encoded);
    }
}
