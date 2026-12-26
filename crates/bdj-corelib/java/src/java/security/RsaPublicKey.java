package java.security;

import java.io.IOException;
import java.math.BigInteger;
import java.security.interfaces.RSAPublicKey;

final class RsaPublicKey extends HostKey implements RSAPublicKey {
    static final String OID = "1.2.840.113549.1.1.1";
    static final byte[] ALGORITHM = Der.encode(Der.SEQUENCE, new byte[][] {Der.encodeOid(OID), {Der.NULL, 0}});

    private final BigInteger modulus;
    private final BigInteger exponent;

    RsaPublicKey(BigInteger modulus, BigInteger exponent) {
        super("RSA", encodePublic(ALGORITHM,
                Der.encode(Der.SEQUENCE, new byte[][] {Der.encode(modulus), Der.encode(exponent)})));
        this.modulus = modulus;
        this.exponent = exponent;
    }

    static RsaPublicKey decode(byte[] encoded) throws IOException {
        Der info = Der.of(encoded);
        parameters(info.next(Der.SEQUENCE), OID);
        Der key = Der.of(info.next(Der.BIT_STRING).bits());
        return new RsaPublicKey(key.next(Der.INTEGER).integer(), key.next(Der.INTEGER).integer());
    }

    public BigInteger getModulus() {
        return modulus;
    }

    public BigInteger getPublicExponent() {
        return exponent;
    }
}
